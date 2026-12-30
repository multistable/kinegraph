# SPDX-License-Identifier: Apache-2.0
"""How long a stopped worker for the Temporal runner waits for Temporal's, and what it raises.

Temporal's client and its worker of each queue are stood in for, and no server is started. The
worker runs on an event loop whose clock moves to the end of each wait at once (`Clock`), so that a
test reads the seconds that the worker waited, whole, and waits none of them.
"""

import asyncio
import gc
import logging
import selectors
import signal
import sys

import pytest
import temporalio.worker
from shop import EXAMPLES, ORDER, plain
from temporal import connects, ran

from kinegraph import effect
from kinegraph.sdk.temporal import Worker

# When the worker is stopped, or a worker of Temporal's ends by itself, in seconds after the start:
# long after any limit that would be counted from the start has passed.
AN_HOUR = 3600.0

# What the worker says where a worker of Temporal's has not ended.
LEFT = "Temporal's worker did not end within 5 s of the worker's stop: it is waited for no longer"


class Clock(selectors.DefaultSelector):
    """What an event loop waits with, which moves the loop's time on in place of waiting.

    Where the loop waits for a timer, its time moves to that timer's at once. Where it has none, it
    waits for what is sent to it, as any loop does.
    """

    def __init__(self) -> None:
        """Starts the loop's time at none."""
        super().__init__()
        self.now = 0.0

    def select(self, timeout: float | None = None) -> list[tuple[selectors.SelectorKey, int]]:
        """Returns what is ready, and moves the time on where nothing is before the next timer."""
        ready = super().select(None if timeout is None else 0)
        if timeout is not None and not ready:
            self.now += timeout
        return ready


class Clocked(asyncio.SelectorEventLoop):
    """An event loop whose time is that of a `Clock`."""

    def __init__(self, clock: Clock) -> None:
        """Makes the loop, which waits with the clock."""
        super().__init__(clock)
        self._told = clock

    def time(self) -> float:
        """Returns the clock's time."""
        return self._told.now


class Ending:
    """Temporal's worker of one queue, stood in for, which ends as long after its stop as is said.

    Temporal's own ends its `run`, and its shutdown returns a turn of the event loop later. Here
    each has seconds of its own, so that a test tells which of the two the worker waits for.
    """

    def __init__(
        self,
        shutdown: float | Exception | None,
        run: float | Exception | None,
        fails: tuple[float, Exception] | None = None,
    ) -> None:
        """Holds how many seconds after its shutdown is asked for that returns, and its `run` ends.

        Either is none where it never does, as where Temporal is away, or the error that it ends
        with at once. `fails` is the error that ends its `run` where it ends by itself, after so
        many seconds.
        """
        self._shutdown = shutdown
        self._run = run
        self._fails = fails
        self._asked = asyncio.Event()

    async def run(self) -> None:
        """Runs for its seconds once its shutdown is asked for, or raises its error at its time."""
        if self._fails is not None:
            after, error = self._fails
            await asyncio.sleep(after)
            raise error
        await self._asked.wait()
        await over(self._run)

    async def shutdown(self) -> None:
        """Shuts the worker down, in the seconds that it takes."""
        self._asked.set()
        await over(self._shutdown)


async def over(end: float | Exception | None) -> None:
    """Returns once so many seconds have passed, or never where it is none, or raises the error."""
    if isinstance(end, Exception):
        raise end
    if end is None:
        await asyncio.Event().wait()
    else:
        await asyncio.sleep(end)


def served(monkeypatch: pytest.MonkeyPatch, stop: float | None, **queues: Ending) -> Clock:
    """Returns the clock of a worker that `ran` is then to run, over a stand-in for each queue.

    The program is sent `SIGTERM` after so many seconds of the clock, or not at all.
    """
    clock = Clock()

    def looped() -> Clocked:
        """Returns the event loop that the worker runs on, with the program's stop to come."""
        loop = Clocked(clock)
        if stop is not None:
            loop.call_at(stop, signal.raise_signal, signal.SIGTERM)
        return loop

    def made(_client: object, *, task_queue: str, **_given: object) -> Ending:
        """Returns the stand-in for Temporal's worker of a queue."""
        return queues[task_queue]

    connects(monkeypatch)
    monkeypatch.setattr("asyncio.events.new_event_loop", looped)
    monkeypatch.setattr(temporalio.worker, "Worker", made)
    monkeypatch.setattr(sys, "argv", ["worker"])
    return clock


def of_two_queues() -> Worker:
    """Returns a worker that carries a kind of `desk` and one of `shop`."""
    desk = effect("desk.order@1", examples=EXAMPLES)(plain)
    return Worker([ORDER, desk], address="127.0.0.1:7233")


def raises(first: Exception) -> None:
    """Runs a worker of two queues, which raises that error, and lets asyncio write of the others.

    What asyncio writes of an error that nobody read, it writes as the task that ended with it is
    collected; and the tasks are held for as long as the error that was raised holds its frames.
    """
    with pytest.raises(type(first)) as raised:
        ran(of_two_queues(), signal.SIGTERM)
    assert raised.value is first
    del raised
    first.__traceback__ = None
    gc.collect()


def test_a_stopped_worker_ends_within_five_seconds_though_temporal_is_away(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A stopped worker ends five seconds after its stop, though Temporal's workers do not end.

    Scenario: a worker of two queues is stopped an hour after its start, and the shutdown of
    Temporal's worker of each queue never returns, as where Temporal is away.

    Expected behavior:
    - `run()` returns five seconds after the stop, and not sooner or later, with no error;
    - the worker says once at warning that Temporal's worker did not end in that time.
    """
    clock = served(monkeypatch, AN_HOUR, desk=Ending(None, None), shop=Ending(None, None))

    ran(of_two_queues(), signal.SIGTERM)

    assert clock.now == AN_HOUR + 5
    assert [(each.levelno, each.getMessage()) for each in caplog.records] == [
        (logging.WARNING, LEFT)
    ]


def test_a_stopped_worker_waits_for_each_of_temporal_s_workers_that_ends(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A stopped worker ends as the last of Temporal's workers does, where each ends in time.

    Scenario: a worker of two queues is stopped an hour after its start, and the shutdown of
    Temporal's worker takes one second on one queue, and four on the other.

    Expected behavior:
    - `run()` returns four seconds after the stop, with no error;
    - the worker says nothing.
    """
    clock = served(monkeypatch, AN_HOUR, desk=Ending(1, 1), shop=Ending(4, 4))

    ran(of_two_queues(), signal.SIGTERM)

    assert clock.now == AN_HOUR + 4
    assert caplog.records == []


@pytest.mark.parametrize(
    ("shutdown", "run"),
    [pytest.param(1, 2, id="its-run-last"), pytest.param(2, 1, id="its-shutdown-last")],
)
def test_a_stopped_worker_waits_for_each_shutdown_and_for_each_run(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture, shutdown: float, run: float
) -> None:
    """A stopped worker ends once each worker of Temporal's has shut down and its run has ended.

    Scenario: a worker is stopped an hour after its start; of Temporal's worker of each queue the
    shutdown returns one second after the stop and the run ends two after it, or the other way.

    Expected behavior:
    - `run()` returns two seconds after the stop, with the last of the two;
    - the worker says nothing.
    """
    each = {"desk": Ending(shutdown, run), "shop": Ending(shutdown, run)}
    clock = served(monkeypatch, AN_HOUR, **each)

    ran(of_two_queues(), signal.SIGTERM)

    assert clock.now == AN_HOUR + 2
    assert caplog.records == []


def test_an_error_of_one_queue_s_worker_ends_run_though_another_s_does_not_end(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """An error of one of Temporal's workers ends `run()`, though another's shutdown never ends.

    Scenario: a worker of two queues that nobody stops, whose worker of Temporal's of one queue
    ends with an error an hour after the start, and whose other's shutdown never returns.

    Expected behavior:
    - `run()` raises that error, as it came, five seconds after it;
    - the worker says once at warning that Temporal's worker did not end in that time.
    """
    ended = RuntimeError("Activity worker failed")
    failing = Ending(0, 0, fails=(AN_HOUR, ended))
    clock = served(monkeypatch, None, desk=Ending(None, None), shop=failing)

    with pytest.raises(RuntimeError) as raised:
        ran(of_two_queues(), signal.SIGTERM)

    assert raised.value is ended
    assert clock.now == AN_HOUR + 5
    assert [(each.levelno, each.getMessage()) for each in caplog.records] == [
        (logging.WARNING, LEFT)
    ]


def test_the_errors_of_two_queues_workers_are_all_read_and_the_first_is_raised(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """Where Temporal's workers of two queues end with errors, `run()` raises the first of them.

    Scenario: a worker of two queues that nobody stops, whose worker of Temporal's of each queue
    ends with an error of its own, as where Temporal holds no namespace of the name told.

    Expected behavior:
    - `run()` raises the error of the first queue by name, as it came;
    - nothing is written of the other, which asyncio writes of where nobody has read it.
    """
    desk, shop = RuntimeError("desk is refused"), RuntimeError("shop is refused")
    fails = {"desk": (AN_HOUR, desk), "shop": (AN_HOUR, shop)}
    served(monkeypatch, None, **{queue: Ending(0, 0, fails=how) for queue, how in fails.items()})

    raises(desk)

    assert caplog.records == []


def test_the_error_of_a_shutdown_is_raised_before_that_of_a_run(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """Where a shutdown and a run of Temporal's workers end with errors, the shutdown's is raised.

    Scenario: a worker of two queues that nobody stops; Temporal's worker of the first ends with an
    error, and the shutdown of the other's, which that end asks for, fails with one of its own.

    Expected behavior:
    - `run()` raises the error of the shutdown, as it came;
    - nothing is written of the other, which asyncio writes of where nobody has read it.
    """
    ended, shut = RuntimeError("desk ended"), ValueError("shop does not shut down")
    failing = Ending(0, 0, fails=(AN_HOUR, ended))
    served(monkeypatch, None, desk=failing, shop=Ending(shut, 0))

    raises(shut)

    assert caplog.records == []
