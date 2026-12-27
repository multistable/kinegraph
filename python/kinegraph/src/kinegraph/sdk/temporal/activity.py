# SPDX-License-Identifier: Apache-2.0
"""The one activity of a worker for the Temporal runner: each job of its queues, done (temporal §5).

Temporal's library hands the activity every job of the queues that the worker asks on, whatever its
type, and the activity looks the kind up itself, by the type, which is the kind as a node writes
it. Its one argument is the job as worker §2 writes it, without `deadline`, which the activity
reads from Temporal: the instant at which the attempt started, and its `timeout_seconds`. What
the work gives crosses as temporal §5 writes it: a result as the activity's result, and a
failure as an application failure of Temporal's, written whole by this module.
"""

import asyncio
import json
import logging
import math
from collections.abc import Awaitable, Callable, Sequence
from datetime import UTC, datetime, timedelta
from pathlib import Path
from typing import NoReturn, TypedDict

import temporalio.activity
from pydantic import BaseModel, ConfigDict, JsonValue, TypeAdapter, ValidationError
from temporalio.api.common.v1 import Payload
from temporalio.api.failure.v1 import ApplicationFailureInfo, Failure
from temporalio.common import RawValue
from temporalio.exceptions import FailureError

from kinegraph.formats.runs.calls import EffectJob, SettleFailure
from kinegraph.sdk import carried as kinds
from kinegraph.sdk.carried import Carried, named, not_carried
from kinegraph.sdk.secret import NotInForm

# What the worker says of a job that it cannot read, and of work that a stop cancels.
_LOG = logging.getLogger(__name__)

# The encoding of a value that crosses, as one JSON text in plain JSON (temporal §10).
_JSON = b"json/plain"

MOST_WAIT = 315_576_000_000
"""The longest wait before a next try that a failure crosses with, in seconds (temporal §5).

It is where the range of a protobuf `Duration`, a delay of Temporal's, ends, and the worker writes
a longer wait as this most: the next attempt's earliest instant is then the last instant either
way (types §2.6), and the attempt's `failure` shows the most. A wait crosses at the grain of a
`Duration`, whole nanoseconds.
"""

# The nanoseconds of a second.
_NANOS = 1_000_000_000


class _Failure(BaseModel):
    """A failure, as the body that an attempt gives holds it: the object of errors §1, whole."""

    model_config = ConfigDict(extra="forbid")

    type: str
    message: str
    details: dict[str, JsonValue] | None = None
    retryable: bool
    retry_after_seconds: float | None = None


class _Result(BaseModel):
    """The body of an attempt whose work succeeded, as worker §3 writes it, whole."""

    model_config = ConfigDict(extra="forbid")

    protocol: int
    key: str
    attempt: int
    result: JsonValue


class _Failed(BaseModel):
    """The body of an attempt whose work did not succeed, as worker §3 writes it, whole."""

    model_config = ConfigDict(extra="forbid")

    protocol: int
    key: str
    attempt: int
    failure: _Failure


# How an attempt's body is read, and how a job's argument is read before its deadline is put in.
_SETTLED = TypeAdapter(_Result | _Failed)
_OBJECT = TypeAdapter(dict[str, JsonValue])


def options(
    queue: str, activity: Callable[[Sequence[RawValue]], Awaitable[RawValue]], max_jobs: int
) -> "Options":
    """Returns what Temporal's worker for one queue is made with, beside its client.

    It holds `max_jobs` attempts at once, sends a heartbeat as often as the worker beats, and
    cancels the work of each attempt at once where it stops, as a worker over HTTP does.
    """
    beat = timedelta(seconds=kinds.BEAT_SECONDS)
    return Options(
        task_queue=queue,
        activities=[activity],
        max_concurrent_activities=max_jobs,
        max_heartbeat_throttle_interval=beat,
        default_heartbeat_throttle_interval=beat,
        graceful_shutdown_timeout=timedelta(0),
    )


class Options(TypedDict):
    """What Temporal's worker for one queue is made with, beside its client, by `options`."""

    task_queue: str
    activities: Sequence[Callable[[Sequence[RawValue]], Awaitable[RawValue]]]
    max_concurrent_activities: int
    max_heartbeat_throttle_interval: timedelta
    default_heartbeat_throttle_interval: timedelta
    graceful_shutdown_timeout: timedelta


def carrying(
    carried: Sequence[Carried], secrets: Path | None
) -> Callable[[Sequence[RawValue]], Awaitable[RawValue]]:
    """Returns the activity that does each job of the kinds carried, with the folder of secrets.

    A job of a kind that it does not carry, and one that it cannot read, is said in its log by
    the ids of Temporal's that name its attempt, and is given nothing back, with no heartbeat:
    the attempt ends as one that nobody settles ends (worker §4), and the worker goes on.
    """
    by_kind = {f"{handler.kind}@{handler.version}": handler for handler in carried}

    @temporalio.activity.defn(dynamic=True)
    async def attempted(given: Sequence[RawValue]) -> RawValue:
        """Does one attempt at a job of a kind carried, and gives what crosses of it."""
        info = temporalio.activity.info()
        attempt = f"activity `{info.activity_id}`, execution `{info.workflow_id}`"
        handler = by_kind.get(info.activity_type)
        if handler is None:
            not_carried(attempt)
            temporalio.activity.raise_complete_async()
        job = _job(given, info)
        if job is None:
            _unread(attempt)
        return await _done(handler, job, secrets, attempt)

    return attempted


def _unread(attempt: str) -> NoReturn:
    """Says that the job of an attempt cannot be read, and gives nothing back for it."""
    _LOG.error(
        "the job of the attempt at %s cannot be read: the worker gives nothing back for the "
        "attempt",
        attempt,
    )
    temporalio.activity.raise_complete_async()


def _job(given: Sequence[RawValue], info: temporalio.activity.Info) -> EffectJob | None:
    """Returns the job that the activity's one argument holds, with its deadline, or none.

    It is none where there is not one argument, or it is not one JSON object in plain JSON, or
    Temporal keeps no time for the attempt, or the object is not a job of an effect.
    """
    if len(given) != 1 or given[0].payload.metadata.get("encoding") != _JSON:
        return None
    timeout = info.start_to_close_timeout
    if timeout is None:
        return None
    try:
        read = _OBJECT.validate_json(given[0].payload.data)
        read["deadline"] = _instant(info.started_time + timeout)
        return EffectJob.model_validate(read, extra="ignore")
    except ValidationError:
        return None


def _instant(at: datetime) -> str:
    """Returns an instant as the engine writes one: in UTC, with `Z`, and a fraction where any."""
    whole = at.astimezone(UTC).strftime("%Y-%m-%dT%H:%M:%S")
    fraction = f"{at.microsecond:06d}".rstrip("0")
    return f"{whole}.{fraction}Z" if fraction else f"{whole}Z"


async def _done(handler: Carried, job: EffectJob, secrets: Path | None, attempt: str) -> RawValue:
    """Does the work of an attempt, beating while it runs, and gives what crosses of it.

    Where Temporal cancels the activity, the work is cancelled and waited for. Where the cancel
    is a stop's, nothing is given back, as a worker that dies gives nothing back; where it is
    Temporal's own, it is raised as it came, and Temporal's library answers it.
    """
    work = asyncio.create_task(handler.attempt(job, secrets=secrets))
    try:
        while not (await asyncio.wait({work}, timeout=kinds.BEAT_SECONDS))[0]:
            temporalio.activity.heartbeat()
    except asyncio.CancelledError:
        work.cancel()
        await asyncio.wait({work})
        if temporalio.activity.is_worker_shutdown():
            _LOG.warning(
                "the work of the attempt at %s is cancelled: the worker stopped, and gives "
                "nothing back for the attempt",
                named(job),
            )
            temporalio.activity.raise_complete_async()
        raise
    try:
        body = kinds.ended(job, work)
    except NotInForm:
        _unread(attempt)
    return crossed(body, named(job))


def crossed(body: SettleFailure | dict[str, JsonValue], said: str) -> RawValue:
    """Returns the activity's result that an attempt's body holds, or raises its failure.

    `said` is how a line names the attempt, which is the failure's text in Temporal's log, so that
    the log holds ids alone: what the failure holds crosses in its proto. A body is read as worker
    §3 writes it, whole, with no key that it does not name, as the engine reads a body that is
    settled over HTTP; a withheld secret's value that stands in a key leaves it so.

    Raises:
        FailureError: The body's failure, as an application failure of Temporal's whose type is
            the error's type, whose message is its message, whose one detail is its details, and
            which is not to be tried again where it is not retryable, with its wait. Of a body
            that is not read, an application failure whose type is empty and whose message is
            `said`, which the runner reads as `failure.violated` (temporal §5): it is to be tried
            again where the body's failure says `retryable` as `true`, and holds nothing else.

    """
    read = body.model_dump(mode="json", by_alias=True) if isinstance(body, SettleFailure) else body
    try:
        settled = _SETTLED.validate_python(read)
    except ValidationError:
        settled = None
    if settled is None:
        _unformed(read, said)
    if isinstance(settled, _Result):
        return RawValue(_payload(settled.result))
    failure = settled.failure
    info = ApplicationFailureInfo(type=failure.type, non_retryable=not failure.retryable)
    if failure.details is not None:
        info.details.payloads.append(_payload(failure.details))
    wait = failure.retry_after_seconds
    if wait is not None:
        capped = min(wait, MOST_WAIT)
        whole = math.floor(capped)
        nanos = round((capped - whole) * _NANOS)
        info.next_retry_delay.seconds = whole + nanos // _NANOS
        info.next_retry_delay.nanos = nanos % _NANOS
    proto = Failure(message=failure.message, application_failure_info=info)
    raise FailureError(said, failure=proto, exc_args=(said,)) from None


def _unformed(read: dict[str, JsonValue], said: str) -> NoReturn:
    """Raises the failure of a body that is not read, which carries the attempt's ids alone.

    Its type is empty, which is written as no error type is, so that the runner reads it as
    `failure.violated`; nothing of the body crosses, and no error that holds it is chained.

    Raises:
        FailureError: Always.

    """
    failure = read.get("failure")
    retryable = isinstance(failure, dict) and failure.get("retryable") is True
    info = ApplicationFailureInfo(type="", non_retryable=not retryable)
    proto = Failure(message=said, application_failure_info=info)
    raise FailureError(said, failure=proto, exc_args=(said,))


def _payload(value: JsonValue) -> Payload:
    """Returns a value as one JSON text in plain JSON, written as the worker writes a body."""
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    return Payload(metadata={"encoding": _JSON}, data=text.encode())
