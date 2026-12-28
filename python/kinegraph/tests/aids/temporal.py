# SPDX-License-Identifier: Apache-2.0
"""How the tests of the worker for the Temporal runner hand its activities a job, and read them.

An activity runs in Temporal's own test environment, `ActivityEnvironment`, which starts no
server: it gives the activity the attempt's info that a test sets, records each heartbeat, and
cancels the activity as Temporal's library would. Where the activity gives nothing back, it calls
Temporal's `raise_complete_async`, which a test replaces with one that records the call. The type
that Temporal's library names an activity by is read from its definition, as the library reads it
when its worker is made (`named`).
"""

import asyncio
import dataclasses
import json
from collections.abc import Sequence
from dataclasses import dataclass, field
from datetime import UTC, datetime, timedelta
from pathlib import Path
from typing import NoReturn

import pytest
import temporalio.activity
from pydantic import JsonValue, TypeAdapter
from temporalio.api.common.v1 import Payload
from temporalio.common import RawValue
from temporalio.testing import ActivityEnvironment

from kinegraph.sdk.carried import Carried
from kinegraph.sdk.temporal.activity import Activity, carrying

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
