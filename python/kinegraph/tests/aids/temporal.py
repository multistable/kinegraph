# SPDX-License-Identifier: Apache-2.0
"""How the tests of the worker for the Temporal runner hand its activities a job, and read them.

An activity runs in Temporal's own test environment, `ActivityEnvironment`, which starts no
server: it gives the activity the attempt's info that a test sets, records each heartbeat, and
cancels the activity as Temporal's library would. Where the activity gives nothing back, it calls
Temporal's `raise_complete_async`, which a test replaces with one that records the call. The type
that Temporal's library names an activity by is read from its definition, as the library reads it
when its worker is made (`named`).

Where a worker serves, Temporal's client (`connects`) and Temporal's worker of each queue (`Stood`)
are stood in for, and `ran` runs the worker until a signal stops it. Where a worker reaches Temporal
by several tries, `Tried` stands in for the client and for the waits between them, `finds` for the
system's resolver, and `until` reaches it until it is told to stop.

What waits by the event loop's time runs on a loop (`Clocked`) whose clock moves to the end of each
wait at once (`Clock`), so that a test reads the seconds of a wait, whole, and waits none of them.
"""

import asyncio
import dataclasses
import json
import os
import selectors
import signal
import socket
from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta
from pathlib import Path
from types import FrameType
from typing import NoReturn

import pytest
import temporalio.activity
import temporalio.client
from pydantic import JsonValue, TypeAdapter
from temporalio.api.common.v1 import Payload
from temporalio.common import RawValue
from temporalio.testing import ActivityEnvironment

from kinegraph import Worker
from kinegraph.sdk.carried import Carried
from kinegraph.sdk.temporal import Worker as OnTemporal
from kinegraph.sdk.temporal import connect as connecting
from kinegraph.sdk.temporal.activity import Activity, carrying
from kinegraph.sdk.temporal.told import Told

# The instant at which the tests' attempts start, as Temporal keeps it, and the job's deadline
# then, half a minute later, as the engine writes it.
STARTED = datetime(2026, 12, 21, 10, 0, tzinfo=UTC)
DEADLINE = "2026-12-21T10:00:30Z"

# How a line names the attempts of the tests by Temporal's ids.
NAMED_BY_TEMPORAL = "activity `a1`, program `shop/r1`"


class CompletedAsyncError(Exception):
    """Raised where the activity gives nothing back, in place of Temporal's own exception."""


def argument(handed: dict[str, JsonValue], encoding: bytes = b"json/plain") -> RawValue:
    """Returns the activity's one argument for a job: the job without `deadline`, in plain JSON."""
    without = {name: value for name, value in handed.items() if name != "deadline"}
    data = json.dumps(without).encode()
    return RawValue(Payload(metadata={"encoding": encoding}, data=data))


@dataclass
class Attempt:
    """Temporal's test environment for one attempt, and what the activity did in it."""

    environment: ActivityEnvironment
    beats: list[int] = field(default_factory=list[int])
    """The number of details that each heartbeat sent, in order."""
    completed: int = 0
    """How many times the activity gave nothing back."""


def activity(
    monkeypatch: pytest.MonkeyPatch, kind: str = "shop.order@1", timeout: float | None = 30
) -> Attempt:
    """Returns the environment of an attempt at a job of a kind, with its time in seconds.

    The attempt started at `STARTED`, and Temporal keeps no time for it where `timeout` is none.
    """
    environment = ActivityEnvironment()
    environment.info = dataclasses.replace(
        environment.info,
        activity_id="a1",
        activity_type=kind,
        workflow_id="shop/r1",
        started_time=STARTED,
        start_to_close_timeout=None if timeout is None else timedelta(seconds=timeout),
    )
    made = Attempt(environment)

    def beat(*details: object) -> None:
        made.beats.append(len(details))

    def complete() -> NoReturn:
        made.completed += 1
        raise CompletedAsyncError

    environment.on_heartbeat = beat
    monkeypatch.setattr(temporalio.activity, "raise_complete_async", complete)
    return made


def attempted(
    made: Attempt, carried: Sequence[Carried], *given: RawValue, secrets: Path | None = None
) -> RawValue:
    """Runs the activity of the attempt's type, of a worker that carries the kinds given.

    The activity is handed the arguments given, and the worker finds its secrets under the
    folder given, or under none.
    """
    done = typed(carrying(carried, secrets), made.environment.info.activity_type)

    async def run() -> RawValue:
        return await made.environment.run(done, *given)

    return asyncio.run(run())


def named(activity: Activity) -> str | None:
    """Returns the type that Temporal's library names an activity by, or none where it takes any."""
    definition = temporalio.activity._Definition.must_from_callable(activity)  # noqa: SLF001 # pyright: ignore[reportPrivateUsage, reportUnknownMemberType] -- the library's own reading of an activity's type, which no public name gives
    return definition.name


def typed(activities: Sequence[Activity], activity_type: str) -> Activity:
    """Returns the one activity that Temporal's library names by the type given."""
    [found] = [activity for activity in activities if named(activity) == activity_type]
    return found


def value(raw: RawValue) -> JsonValue:
    """Returns the JSON value that a value crosses as, judged to be one text in plain JSON."""
    assert raw.payload.metadata["encoding"] == b"json/plain"
    return TypeAdapter(JsonValue).validate_json(raw.payload.data)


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


def ran(worker: Worker | OnTemporal, stop: signal.Signals) -> None:
    """Runs a worker until it returns, where a signal that it does not hear ends no other test."""

    def heard(_number: int, _frame: FrameType | None) -> None:
        """Hears a signal that the worker does not."""

    before = signal.signal(stop, heard)
    try:
        worker.run()
    finally:
        signal.signal(stop, before)


def connects(monkeypatch: pytest.MonkeyPatch) -> list[tuple[str, object]]:
    """Stands in for Temporal's client, which connects at once.

    Returns where the address and the Temporal namespace of each connection are recorded.
    """
    connected: list[tuple[str, object]] = []

    async def connect(address: str, **given: object) -> object:
        connected.append((address, given["namespace"]))
        return object()

    monkeypatch.setattr(temporalio.client.Client, "connect", connect)
    return connected


# What Temporal's library says where it cannot connect, which holds the address.
LIBRARY = "Failed client connect: Server connection error: t.example:7233 is not there"


def finds(monkeypatch: pytest.MonkeyPatch) -> list[str]:
    """Stands in for the system's resolver, which finds each name that it is asked for.

    Returns where each name is recorded as it is asked for.
    """
    asked: list[str] = []

    def found(host: str, _port: None) -> list[str]:
        asked.append(host)
        return ["an address"]

    monkeypatch.setattr(socket, "getaddrinfo", found)
    return asked


class Waited:
    """The connect module's `asyncio`, which records each wait between two tries and ends it.

    Each other name is `asyncio`'s own. What `between` does is done at each wait.
    """

    def __init__(self, between: Callable[[int], None]) -> None:
        """Makes the module, with no wait recorded."""
        self.waits: list[float] = []
        self._between = between

    def __getattr__(self, name: str) -> object:
        """Returns `asyncio`'s own name."""
        return getattr(asyncio, name)

    async def sleep(self, wait: float) -> None:
        """Records a wait, and does what is done between two tries."""
        self.waits.append(wait)
        self._between(len(self.waits))


class Tried:
    """Temporal's own way to connect, stood in for: it fails as many times as is said, and records.

    `handed` holds what each try handed Temporal's library, and `waited` each wait between two.
    """

    def __init__(
        self,
        monkeypatch: pytest.MonkeyPatch,
        fails: int,
        between: Callable[[int], None] = lambda _waits: None,
        raised: Exception | None = None,
    ) -> None:
        """Stands in for the client's `connect` and for the wait between two tries."""
        self.handed: list[tuple[str, dict[str, object]]] = []
        self.client = object()
        self.waited = Waited(between)
        error = raised or RuntimeError(LIBRARY)

        async def connected(address: str, **given: object) -> object:
            self.handed.append((address, given))
            if len(self.handed) <= fails:
                raise error
            return self.client

        monkeypatch.setattr(temporalio.client.Client, "connect", connected)
        monkeypatch.setattr(connecting, "asyncio", self.waited)

    def reached(self, *, ca: Path | None = None, key: Path | None = None) -> object:
        """Returns what a worker that is never stopped reaches, told the files given."""
        return asyncio.run(until(asyncio.Event(), ca=ca, key=key))


async def until(
    stopped: asyncio.Event,
    *,
    address: str = "t.example:7233",
    ca: Path | None = None,
    key: Path | None = None,
) -> object:
    """Returns what a worker that is stopped once `stopped` is set reaches, told what is given."""
    tls = ca is not None or key is not None
    told = Told(address, "prod", tls=tls, ca=ca, api_key_file=key, queues=("shop",))
    stopping = asyncio.create_task(stopped.wait())
    try:
        return await connecting.reached(told, stopping)
    finally:
        stopping.cancel()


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
