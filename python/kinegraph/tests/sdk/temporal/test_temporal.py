# SPDX-License-Identifier: Apache-2.0
"""The tests of `kinegraph.sdk.temporal`'s `Worker`, and of the extra that it is built with.

Two programs run in a process of their own, so that what they load is theirs alone: one of the
worker over HTTP, and one without Temporal's library. Where a worker serves, Temporal's client
and Temporal's worker of each queue are stood in for, and no server is started.
"""

import asyncio
import os
import signal
import subprocess
import sys
from collections.abc import Sequence
from pathlib import Path
from types import FrameType

import pytest
import temporalio.client
import temporalio.worker
from programs import environment, program
from shop import EXAMPLES, INVENTED, ORDER, plain
from temporalio.common import RawValue

from kinegraph import effect
from kinegraph.sdk import worker as http
from kinegraph.sdk.carried import Carried
from kinegraph.sdk.temporal import Worker
from kinegraph.sdk.temporal import connect as connecting
from kinegraph.sdk.temporal.activity import RAW, Activity, options
from kinegraph.sdk.temporal.connect import TRY_LIMIT
from kinegraph.server import NotStarted

# A program that loads every module of the package but `kinegraph.sdk.temporal`, as a worker over
# HTTP does, and writes each module of Temporal's library that is then loaded.
HTTP = """
import sys

import kinegraph
import kinegraph.sdk.carried
import kinegraph.sdk.serving
import kinegraph.formats.access.space
import kinegraph.sdk.worker
import kinegraph.client.runs

print(sorted(name for name in sys.modules if name.split(".")[0] == "temporalio"))
"""

# A program in which the top module named by its one argument cannot be found, as where it is
# not installed, and which writes what importing `kinegraph.sdk.temporal` then raises.
WITHOUT = """
import sys


class Missing:
    def find_spec(self, name, path=None, target=None):
        if name.split(".")[0] == sys.argv[1]:
            raise ModuleNotFoundError(f"No module named {name!r}", name=name)
        return None


sys.meta_path.insert(0, Missing())
try:
    import kinegraph.sdk.temporal
except ModuleNotFoundError as missing:
    print(missing)
"""


def test_a_worker_over_http_loads_nothing_of_temporal_s_library(tmp_path: Path) -> None:
    """The package loads Temporal's library only where `kinegraph.sdk.temporal` is imported.

    Scenario: a program imports the package, the worker over HTTP, its loop, what the two loops
    share, a space's form and the client of the runs.

    Expected behavior:
    - no module of Temporal's library is loaded.
    """
    ran = subprocess.run(
        program(tmp_path, HTTP), env=environment(), capture_output=True, text=True, check=True
    )

    assert ran.stdout == "[]\n"


@pytest.mark.parametrize(
    ("top", "said"),
    [
        (
            "temporalio",
            "`kinegraph.sdk.temporal` needs Temporal's library: install `kinegraph[temporal]`.",
        ),
        ("google", "No module named 'google'"),
    ],
)
def test_without_temporal_s_library_the_module_says_which_extra_installs_it(
    tmp_path: Path, top: str, said: str
) -> None:
    """Without Temporal's library, the worker for Temporal says that `kinegraph[temporal]` holds it.

    Scenario: a program imports `kinegraph.sdk.temporal` where Temporal's library cannot be found,
    and where one that the library needs cannot.

    Expected behavior:
    - without Temporal's library, the import raises `ModuleNotFoundError`, saying which extra to
      install;
    - without another, it raises Python's own, as it came.
    """
    ran = subprocess.run(
        program(tmp_path, WITHOUT, top),
        env=environment(),
        capture_output=True,
        text=True,
        check=True,
    )

    assert ran.stdout == said + "\n"


def test_the_manifests_are_the_lock_file_that_a_worker_over_http_writes(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    """With `--manifests`, the worker writes the lock file of a worker over HTTP, byte for byte.

    Scenario: a worker for the Temporal runner and one over HTTP carry the same kinds, given in
    no order, and each is run with `--manifests` as its last argument.

    Expected behavior:
    - each ends with status 0;
    - the two write the same line.
    """
    kinds = [ORDER, effect("shop.refund@1", examples=EXAMPLES)(plain)]
    monkeypatch.setattr(sys, "argv", ["worker", "--manifests"])

    with pytest.raises(SystemExit) as ended:
        Worker(kinds[::-1]).run()
    written = capsys.readouterr().out
    with pytest.raises(SystemExit) as ended_over_http:
        http.Worker(kinds).run()

    assert (ended.value.code, ended_over_http.value.code) == (0, 0)
    assert written == capsys.readouterr().out
    assert written.count("\n") == 1


def test_two_handlers_of_one_kind_and_version_end_the_program(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A worker whose handlers are two of one kind and version ends the program, as over HTTP.

    Scenario: a worker for the Temporal runner is given two handlers of `shop.order@1`, and run.

    Expected behavior:
    - the program ends, with the reason that names the kind and version.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])

    with pytest.raises(SystemExit) as ended:
        Worker([ORDER, effect("shop.order@1", examples=EXAMPLES)(plain)]).run()

    assert ended.value.code == (
        "`shop.order@1` is carried by two handlers: a worker carries one handler for each kind "
        "and version, and its lock file one manifest for each"
    )


@pytest.mark.parametrize(
    ("handlers", "max_jobs", "argument"),
    [([], 1, "handlers"), ([ORDER], 0, "max_jobs")],
)
def test_a_worker_with_no_kind_or_no_slot_is_not_started(
    monkeypatch: pytest.MonkeyPatch, handlers: list[Carried], max_jobs: int, argument: str
) -> None:
    """A worker that carries no kind, or holds no slot, does not start, as over HTTP.

    Scenario: a worker that carries no kind, and one with `max_jobs` of 0, are run.

    Expected behavior:
    - each is refused as `invalid_argument` of its argument, before Temporal is asked anything.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])

    with pytest.raises(NotStarted) as refused:
        Worker(handlers, max_jobs=max_jobs).run()

    assert (refused.value.reason, refused.value.details["argument"]) == (
        "invalid_argument",
        argument,
    )


def test_a_worker_told_no_address_is_not_started(monkeypatch: pytest.MonkeyPatch) -> None:
    """A worker for the Temporal runner told no address does not start.

    Scenario: a worker that carries `shop.order@1` is run with no address, by the code or by
    the variable.

    Expected behavior:
    - it is refused as `invalid_argument` of `address`.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    monkeypatch.delenv("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", raising=False)

    with pytest.raises(NotStarted) as refused:
        Worker([ORDER]).run()

    assert refused.value.details == {
        "argument": "address",
        "expected": "a host and a port, as `127.0.0.1:7233`",
    }


# How long a stood-in worker of Temporal's runs before it is shut down, in seconds, at most: less
# than the time that a test is given.
ALLOWED = 2.0


class Stood:
    """Temporal's worker of one queue, stood in for: made with a client and its options.

    It runs until it is shut down. The last of `queues` to run stops the program with `stop`.
    """

    def __init__(self, made: "list[Stood]", queues: int, stop: signal.Signals) -> None:
        """Holds where the workers made are recorded, how many queues there are, and the stop."""
        self._made = made
        self._queues = queues
        self._stop = stop
        self.client: object = None
        self.options: dict[str, object] = {}
        self.shut = False
        self._stopped = asyncio.Event()

    def __call__(self, client: object, **given: object) -> "Stood":
        """Returns a worker of one queue, made as Temporal's worker is made, and records it."""
        made = Stood(self._made, self._queues, self._stop)
        made.client, made.options = client, given
        self._made.append(made)
        return made

    async def run(self) -> None:
        """Runs until shut down, and sends the stop where every queue's worker runs."""
        running = sum(1 for made in self._made if made.options) == self._queues
        if running and self._made[-1] is self:
            os.kill(os.getpid(), self._stop)
        await asyncio.wait_for(self._stopped.wait(), ALLOWED)

    async def shutdown(self) -> None:
        """Shuts the worker down, which ends its `run`."""
        self.shut = True
        self._stopped.set()


def ran(worker: Worker, stop: signal.Signals) -> None:
    """Runs a worker until it returns, where a signal that it does not hear ends no other test."""

    def heard(_number: int, _frame: FrameType | None) -> None:
        """Hears a signal that the worker does not."""

    before = signal.signal(stop, heard)
    try:
        worker.run()
    finally:
        signal.signal(stop, before)


@pytest.mark.parametrize("stop", [signal.SIGTERM, signal.SIGINT], ids=["SIGTERM", "SIGINT"])
def test_a_worker_serves_each_queue_until_a_signal_shuts_every_one_down(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path, stop: signal.Signals
) -> None:
    """A worker connects as it is told, serves each queue, and shuts each down at a signal.

    Scenario: a worker that carries kinds of `desk` and `shop`, told an address, a Temporal
    namespace, TLS and a file of the API key by the code, with two slots, and a folder of
    secrets by `KINEGRAPH_SECRETS`, is run with Temporal's client and worker stood in for, and
    the making of its activities recorded; once the worker of each queue runs, the program is
    sent `SIGTERM`, or `SIGINT`.

    Expected behavior:
    - Temporal's client is connected once, with the address, the Temporal namespace, the API key
      and TLS that the worker is told, the limit of a try, and the converter that hands every
      value raw;
    - the activities are made once, of the kinds that the worker carries, by kind and version,
      and of the folder that `KINEGRAPH_SECRETS` names;
    - one worker of Temporal's is made for each queue, with that client and the options of the
      queue, whose activities are those activities, the same for both;
    - at the signal, every one is shut down, and `run()` returns.
    """
    key = tmp_path / "key"
    key.write_text(INVENTED, encoding="utf-8")
    connected: list[tuple[str, dict[str, object]]] = []
    client = object()

    async def connect(address: str, **given: object) -> object:
        connected.append((address, given))
        return client

    made: list[Stood] = []
    monkeypatch.setattr(temporalio.client.Client, "connect", connect)
    monkeypatch.setattr(temporalio.worker, "Worker", Stood(made, 2, stop))
    monkeypatch.setattr(sys, "argv", ["worker"])
    secrets = tmp_path / "secrets"
    secrets.mkdir()
    monkeypatch.setenv("KINEGRAPH_SECRETS", str(secrets))
    asked: list[tuple[list[Carried], Path | None]] = []

    async def attempted(*given: RawValue) -> RawValue:
        """An activity that the worker is made with, which no job reaches in this test."""
        return given[0]

    def carrying(carried: Sequence[Carried], folder: Path | None) -> list[Activity]:
        """Records the kinds and the folder of secrets that the activities are made of."""
        asked.append((list(carried), folder))
        return [attempted, attempted]

    monkeypatch.setattr("kinegraph.sdk.temporal.carrying", carrying)
    desk = effect("desk.order@1", examples=EXAMPLES)(plain)
    worker = Worker(
        [ORDER, desk],
        max_jobs=2,
        address="127.0.0.1:7233",
        temporal_namespace="prod",
        tls=True,
        api_key_file=key,
    )

    ran(worker, stop)

    assert connected == [
        (
            "127.0.0.1:7233",
            {
                "namespace": "prod",
                "api_key": INVENTED,
                "tls": True,
                "connect_timeout": TRY_LIMIT,
                "data_converter": RAW,
            },
        )
    ]
    assert asked == [([desk, ORDER], secrets)]
    queued = [options(queue, [attempted, attempted], 2) for queue in ("desk", "shop")]
    assert [(each.client, each.options) for each in made] == [(client, each) for each in queued]
    assert [each.shut for each in made] == [True, True]


def test_a_worker_whose_code_names_no_slots_holds_one_on_each_queue(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A worker holds one attempt at once on each of its queues where its code names no number.

    Scenario: a worker that carries kinds of `desk` and `shop`, and whose code names no slots, is
    run with Temporal's client and worker stood in for, until a signal stops it.

    Expected behavior:
    - Temporal's worker of each of the two queues is made to hold one attempt at once.
    """
    made: list[Stood] = []

    async def connect(_address: str, **_given: object) -> object:
        return object()

    monkeypatch.setattr(temporalio.client.Client, "connect", connect)
    monkeypatch.setattr(temporalio.worker, "Worker", Stood(made, 2, signal.SIGTERM))
    monkeypatch.setattr(sys, "argv", ["worker"])
    desk = effect("desk.order@1", examples=EXAMPLES)(plain)

    ran(Worker([ORDER, desk], address="127.0.0.1:7233"), signal.SIGTERM)

    held = [
        (each.options["task_queue"], each.options["max_concurrent_activities"]) for each in made
    ]
    assert held == [("desk", 1), ("shop", 1)]


def test_a_worker_tries_again_until_it_connects_and_then_serves(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A worker that cannot reach Temporal tries again, and serves once it has (worker §5).

    Scenario: a worker is run where Temporal's library cannot connect twice, and then connects,
    with no wait between two tries; once its queue's worker runs, a signal stops it.

    Expected behavior:
    - the library is asked to connect three times;
    - one worker of Temporal's is made, with the client of the third, and it is shut down.
    """
    monkeypatch.setattr(connecting, "FIRST_TRY_AGAIN", 0.0)
    monkeypatch.setattr(sys, "argv", ["worker"])
    client = object()
    failures = [RuntimeError("Failed client connect"), RuntimeError("Failed client connect")]
    tries: list[str] = []
    made: list[Stood] = []

    async def connect(address: str, **_given: object) -> object:
        tries.append(address)
        if failures:
            raise failures.pop()
        return client

    monkeypatch.setattr(temporalio.client.Client, "connect", connect)
    monkeypatch.setattr(temporalio.worker, "Worker", Stood(made, 1, signal.SIGTERM))

    ran(Worker([ORDER], address="127.0.0.1:7233"), signal.SIGTERM)

    assert tries == ["127.0.0.1:7233"] * 3
    assert [(each.client, each.shut) for each in made] == [(client, True)]


@pytest.mark.parametrize("stop", [signal.SIGTERM, signal.SIGINT], ids=["SIGTERM", "SIGINT"])
@pytest.mark.parametrize("trying", [True, False], ids=["in-a-try", "in-a-wait"])
def test_a_signal_ends_a_worker_that_has_not_connected(
    monkeypatch: pytest.MonkeyPatch, stop: signal.Signals, *, trying: bool
) -> None:
    """A signal ends a worker that has not reached Temporal, in a try or in a wait (worker §5).

    Scenario: a worker is run where Temporal's library does not answer its one try, or cannot
    connect, so that the worker waits a minute; the program is then sent `SIGTERM`, or `SIGINT`.

    Expected behavior:
    - `run()` returns, within the test's time, after one try;
    - the try that did not end is cancelled;
    - no worker of Temporal's is made.
    """
    monkeypatch.setattr(connecting, "FIRST_TRY_AGAIN", 60.0)
    monkeypatch.setattr(sys, "argv", ["worker"])
    tries: list[str] = []
    cancelled: list[bool] = []
    made: list[Stood] = []

    async def connect(address: str, **_given: object) -> object:
        tries.append(address)
        asyncio.get_running_loop().call_later(0.02, os.kill, os.getpid(), stop)
        if not trying:
            why = "Failed client connect"
            raise RuntimeError(why)
        try:
            await asyncio.Event().wait()
        except asyncio.CancelledError:
            cancelled.append(True)
            raise

    monkeypatch.setattr(temporalio.client.Client, "connect", connect)
    monkeypatch.setattr(temporalio.worker, "Worker", Stood(made, 1, stop))

    ran(Worker([ORDER], address="127.0.0.1:7233"), stop)

    assert tries == ["127.0.0.1:7233"]
    assert cancelled == ([True] if trying else [])
    assert made == []


def test_an_error_of_temporal_s_worker_ends_run_and_is_not_tried_again(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """An error of Temporal's worker, once connected, ends `run()` with it (worker §5).

    Scenario: a worker is run where Temporal's library connects, and ends the queue's worker with
    `RuntimeError`, as it does where Temporal holds no Temporal namespace of the name told.

    Expected behavior:
    - `run()` raises that error, as it came;
    - the library was asked to connect once, and the queue's worker was shut down.
    """
    monkeypatch.setattr(sys, "argv", ["worker"])
    tries: list[str] = []
    made: list[Stood] = []
    refused = RuntimeError("Worker validation failed")

    async def connect(address: str, **_given: object) -> object:
        tries.append(address)
        return object()

    async def ends(_worker: Stood) -> None:
        raise refused

    monkeypatch.setattr(Stood, "run", ends)
    monkeypatch.setattr(temporalio.client.Client, "connect", connect)
    monkeypatch.setattr(temporalio.worker, "Worker", Stood(made, 1, signal.SIGTERM))

    with pytest.raises(RuntimeError) as ended:
        Worker([ORDER], address="127.0.0.1:7233").run()

    assert ended.value is refused
    assert (tries, [each.shut for each in made]) == (["127.0.0.1:7233"], [True])
