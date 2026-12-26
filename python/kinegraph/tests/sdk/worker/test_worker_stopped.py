# SPDX-License-Identifier: Apache-2.0
"""How a signal stops a worker, which runs as a program of its own against the test server.

The program runs in a process of its own, so that a signal that the worker does not handle ends
that process and fails its test, and not the tests' own process. How a worker takes jobs and
settles them is in `test_worker_served.py`.
"""

import asyncio
import queue
import signal
import subprocess
import threading
import time
from datetime import datetime
from pathlib import Path
from typing import IO

import pytest
from desk import GO_ON, PROBLEM, UNAVAILABLE, Desk, answered, raw
from jobs import NAMED, beat, by_call, calls, job, jobs, take
from programs import environment, program
from shop import EXAMPLES, Order, Slip

from kinegraph import Job, effect
from kinegraph.formats.runs.calls import EffectJob
from kinegraph.sdk.serving import Serving
from kinegraph.server import Server

# A program that carries `shop.wait@1`, whose work waits until it is cancelled, and says on its
# standard output when its work starts, when it is cancelled, and when `run()` returns. It beats
# every twentieth of a second, and waits a second before it asks a refused call again.
PROGRAM = '''
import asyncio
import sys

from kinegraph import Job, Worker, effect
from kinegraph import server
from kinegraph.sdk import serving
from shop import EXAMPLES, Order, Slip

serving._BEAT_SECONDS = 0.05
server._FIRST_WAIT = 1.0


@effect("shop.wait@1", examples=EXAMPLES)
async def waits(job: Job, config: Order) -> Slip:
    """Wait until cancelled."""
    print("started", flush=True)
    try:
        await asyncio.Event().wait()
    except asyncio.CancelledError:
        print("cancelled", flush=True)
        raise
    return Slip(slip_id=config.order_id)


Worker([waits], server=sys.argv[1], space="shop").run()
print("returned", flush=True)
'''

# What the worker says where a refused call is asked again after its first wait.
WAITS = "`{}` is refused as `server_unreachable`: asking again after 1.0 seconds, and again until it is answered"  # noqa: E501 -- the line as the worker writes it

# What the worker says of the work that a stop cancels.
STOPPED = f"the work of the attempt at {NAMED} is cancelled: the worker stopped"


# How long a test waits for the program to make its first calls and then to end, in seconds,
# both together: less than the time that a test is given.
ALLOWED = 3.0


def stopped(
    desk: Desk, tmp_path: Path, stop: signal.Signals, asked: int, said: str | None = None
) -> tuple[int, list[str], list[str]]:
    """Runs the program, and sends it the signal once it has made its `asked`th call.

    Where a line is given, the signal waits until the program has said it on its standard error;
    else it comes a tenth of a second after the call, or at the program's next call if that comes
    first, so that a call that the program asks then, whether it should or not, is asked before the
    signal. Returns its status, what it wrote on its standard output, and what it said on its
    standard error, each line by line. Its waits end together within 3 seconds of the start, inside
    the test's own time: it fails the test, and signals nothing, where the program has not made its
    first calls or said the line by then, and fails it where the program has not ended by then after
    the signal. No way out of it leaves the program running: one that has not ended is killed.
    """
    with subprocess.Popen(
        program(tmp_path, PROGRAM, desk.address),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        env=environment(),
    ) as running:
        out, err = running.stdout, running.stderr
        assert out is not None
        assert err is not None
        heard: list[str] = []
        lines: queue.Queue[str] = queue.Queue()
        reader = threading.Thread(target=said_to, args=(err, lines))
        reader.start()
        until = time.monotonic() + ALLOWED
        try:
            if not desk.awaited(asked, until - time.monotonic()):
                heard += drained(lines)
                pytest.fail(
                    f"the worker did not start: it made {len(desk.asked)} of its first {asked} "
                    f"calls in {ALLOWED} seconds, so it was sent no signal; it said {heard}"
                )
            while said is not None and said not in heard:
                try:
                    heard.append(lines.get(timeout=max(until - time.monotonic(), 0)))
                except queue.Empty:
                    pytest.fail(
                        f"the worker did not say {said!r} in {ALLOWED} seconds, but {heard}"
                    )
            if said is None:
                desk.awaited(asked + 1, 0.1)
            running.send_signal(stop)
            try:
                running.wait(timeout=max(until - time.monotonic(), 0))
            except subprocess.TimeoutExpired:
                pytest.fail(
                    f"the worker did not end within {ALLOWED} seconds of its start, after "
                    f"{stop.name}; it said {heard}"
                )
        finally:
            if running.poll() is None:
                running.kill()
                running.wait()
            reader.join()
            heard += drained(lines)
        return running.returncode, out.read().decode().splitlines(), heard


def said_to(err: IO[bytes], lines: queue.Queue[str]) -> None:
    """Puts each line that a program says on its standard error, as it says it."""
    for line in err:
        lines.put(line.decode().rstrip("\n"))


def drained(lines: queue.Queue[str]) -> list[str]:
    """Returns the lines that are said and not yet read, in the order that they were said."""
    taken: list[str] = []
    while not lines.empty():
        taken.append(lines.get_nowait())
    return taken


@pytest.mark.parametrize("stop", [signal.SIGINT, signal.SIGTERM], ids=["SIGINT", "SIGTERM"])
def test_a_signal_stops_the_worker_which_cancels_its_work_and_settles_nothing(
    desk: Desk, tmp_path: Path, stop: signal.Signals
) -> None:
    """`SIGINT` and `SIGTERM` stop a worker: its work is cancelled, and `run()` returns.

    Scenario: a worker's attempt waits, its beats are answered `go_on`, and the program is sent
    the signal once it has beaten for the work.

    Expected behavior:
    - the program ends with status 0, once the work has ended and `run()` has returned;
    - the work is cancelled, the worker says so, and nothing is settled.
    """
    go_on = [GO_ON] * 40
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1"))], beat=go_on)

    status, out, err = stopped(desk, tmp_path, stop, 2)

    assert (status, out, err) == (0, ["started", "cancelled", "returned"], [STOPPED])
    assert "settle" not in {name for name, _ in calls(desk)}


def test_a_signal_stops_a_worker_whose_take_waits_to_be_asked_again(
    desk: Desk, tmp_path: Path
) -> None:
    """A stop that arrives while a refused `take` waits to be asked again ends the wait.

    Scenario: a worker's `take` gets no reply, and the program is sent `SIGTERM` once it has said
    that it waits a second to ask again.

    Expected behavior:
    - the program ends with status 0, and `run()` returns;
    - the `take` is not asked again;
    - the worker says that it waits.
    """
    desk.replies.append(raw(b""))

    status, out, err = stopped(desk, tmp_path, signal.SIGTERM, 1, WAITS.format("take"))

    assert (status, out, err) == (0, ["returned"], [WAITS.format("take")])
    assert calls(desk) == [take(1, 60, "shop.wait@1")]


def test_a_signal_stops_a_worker_whose_beat_waits_to_be_asked_again(
    desk: Desk, tmp_path: Path
) -> None:
    """A stop that arrives while a refused `beat` waits to be asked again settles nothing.

    Scenario: a worker's attempt waits, its beat gets no reply, and the program is sent `SIGTERM`
    once it has said that it waits a second to ask again.

    Expected behavior:
    - the program ends with status 0, once the work has ended and `run()` has returned;
    - the beat is not asked again, and nothing is settled;
    - the worker says that it waits, and that the stop cancels the work.
    """
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1"))], beat=[raw(b"")])

    status, out, err = stopped(desk, tmp_path, signal.SIGTERM, 2, WAITS.format("beat"))

    assert (status, out) == (0, ["started", "cancelled", "returned"])
    assert err == [WAITS.format("beat"), STOPPED]
    assert calls(desk) == [take(1, 60, "shop.wait@1"), beat()]


def test_a_take_said_to_wait_past_what_the_clock_holds_rests_until_the_stop(
    desk: Desk, tmp_path: Path
) -> None:
    """A `take` said to wait past what the clock holds rests, after one asked at once, till a stop.

    Scenario: a worker's first `take` is refused as `unavailable`, with a wait of 2^64 - 1
    seconds; the one that it asks at once holding nothing is answered with no job; and the
    program is sent `SIGTERM` a tenth of a second later, or at a third `take` if one comes first.

    Expected behavior:
    - the program ends with status 0, and `run()` returns;
    - no third `take` is asked: the worker rests, and the wait does not end it.
    """
    farthest = answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", str(2**64 - 1)))
    desk.replies += by_call(take=[farthest, jobs()])

    status, out, _ = stopped(desk, tmp_path, signal.SIGTERM, 2)

    assert (status, out) == (0, ["returned"])
    assert calls(desk) == [take(1, 60, "shop.wait@1"), take(1, 0, "shop.wait@1")]


# The jobs whose work started, of the kind `shop.wait@1` that the test of a stop below carries.
STARTED: list[str] = []


@effect("shop.wait@1", examples=EXAMPLES)
async def waits(job: Job, config: Order) -> Slip:
    """Record that the work started, and wait until it is cancelled."""
    STARTED.append(job.key)
    await asyncio.Event().wait()
    return Slip(slip_id=config.order_id)


def test_an_attempt_stopped_before_its_work_was_first_polled_says_so(
    caplog: pytest.LogCaptureFixture,
) -> None:
    """An attempt that the worker stops before its task begins says so, as one stopped later does.

    `run()` is the package's one door to a worker, and no test can place a signal between the step
    that starts an attempt and the attempt's first step; so this test starts the attempt and
    cancels it as the stop does, through the loop's own routines.

    Scenario: a worker's loop starts an attempt at a job of `shop.wait@1`, as it does where it
    takes the job, and its task is cancelled before its first step, as a stop cancels it.

    Expected behavior:
    - the worker says that the stop cancels the attempt's work;
    - no step of the handler ran.
    """
    STARTED.clear()
    told = Server.told("http://127.0.0.1:9", "shop", {})
    handed = EffectJob.model_validate(job("k1", "shop.wait@1"))

    async def taken_and_stopped() -> None:
        loop = Serving(told, [waits], 1)
        loop._start(handed, datetime.fromisoformat(handed.deadline))  # noqa: SLF001 -- a case that no public door places  # pyright: ignore[reportPrivateUsage] -- a case that no public door places
        held = list(loop._held)  # noqa: SLF001 -- a case that no public door places  # pyright: ignore[reportPrivateUsage] -- a case that no public door places
        for task in held:
            task.cancel()
        await asyncio.gather(*held, return_exceptions=True)
        await asyncio.sleep(0)

    asyncio.run(taken_and_stopped())

    said = [record.getMessage() for record in caplog.records]
    assert (said, STARTED) == ([STOPPED], [])
