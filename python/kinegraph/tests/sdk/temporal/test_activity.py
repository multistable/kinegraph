# SPDX-License-Identifier: Apache-2.0
"""The tests of the activity of a worker for the Temporal runner: what it does with each job.

Each runs the activity in Temporal's test environment, through `tests/aids/temporal.py`, and none
starts a server. `test_activity_crossed.py` holds what a failure crosses as, and
`test_activity_withheld.py` what a secret's value crosses as.
"""

import asyncio
import logging
from collections.abc import Awaitable
from datetime import timedelta
from pathlib import Path

import pytest
from jobs import NAMED, job
from pydantic import JsonValue
from shop import EXAMPLES, ORDER, Order, Slip, quits
from temporal import (
    DEADLINE,
    NAMED_BY_TEMPORAL,
    Activity,
    CompletedAsyncError,
    activity,
    argument,
    attempted,
    value,
)
from temporalio.activity import ActivityCancellationDetails
from temporalio.api.common.v1 import Payload
from temporalio.common import RawValue
from temporalio.exceptions import FailureError

from kinegraph import Job, effect
from kinegraph.formats.runs.calls import EffectJob
from kinegraph.sdk import carried
from kinegraph.sdk.temporal import activity as temporal_activity
from kinegraph.sdk.temporal.activity import carrying, options

# Set when the work of `shop.wait@1` has started, for the attempt that the test runs last, and
# each time that work is cancelled.
WAITING: list[asyncio.Event] = []
CANCELLED: list[bool] = []

# Set by the third heartbeat of the attempt that the test runs last, at which `shop.beat@1` ends.
THIRD: list[asyncio.Event] = []
THIRD_BEAT = 3


@effect("shop.wait@1", examples=EXAMPLES)
async def waits(job: Job, config: Order) -> Slip:
    """Wait until cancelled, and then end a twentieth of a second later."""
    WAITING[-1].set()
    try:
        await asyncio.Event().wait()
    except asyncio.CancelledError:
        await asyncio.sleep(0.05)
        CANCELLED.append(True)
        raise
    return Slip(slip_id=job.key + config.order_id)


@effect("shop.beat@1", examples=EXAMPLES)
async def beats(job: Job, config: Order) -> Slip:
    """End at the third heartbeat."""
    await THIRD[-1].wait()
    return Slip(slip_id=job.key + config.order_id)


class Recorded:
    """A kind carried that records each job that it is handed, and gives a result of null."""

    kind = "shop.order"
    version = "1"

    def __init__(self) -> None:
        """Makes the kind, with no job handed."""
        self.handed: list[tuple[EffectJob, Path | None]] = []

    def manifest(self) -> str:
        """Returns no manifest, which these tests do not read."""
        return "{}"

    async def attempt(
        self, handed: EffectJob, *, secrets: Path | None = None
    ) -> dict[str, JsonValue]:
        """Records the job with the folder of secrets, and gives the body of a result of null."""
        self.handed.append((handed, secrets))
        return {"protocol": 1, "key": handed.key, "attempt": handed.attempt, "result": None}


class Paced:
    """The activity module's `asyncio`, which records the time that each wait for the work takes.

    Each other name is `asyncio`'s own.
    """

    def __init__(self) -> None:
        """Makes the module, with no wait recorded."""
        self.timeouts: list[float | None] = []

    def __getattr__(self, name: str) -> object:
        """Returns `asyncio`'s own name."""
        return getattr(asyncio, name)

    def wait(
        self, tasks: set[asyncio.Task[object]], *, timeout: float | None = None
    ) -> Awaitable[tuple[set[asyncio.Task[object]], set[asyncio.Task[object]]]]:
        """Records the wait's time, and returns `asyncio.wait`'s own wait."""
        self.timeouts.append(timeout)
        return asyncio.wait(tasks, timeout=timeout)


def cancelled(
    made: Activity, details: ActivityCancellationDetails, *, stop: bool
) -> tuple[object, list[bool]]:
    """Returns what the activity ends with where its work, of `shop.wait@1`, is cancelled.

    With it, what `CANCELLED` held at the instant the activity ended, which holds the work's own
    end only where the activity waited for it. Where `stop` holds, the worker stops first, as
    Temporal's library tells an activity of it before it cancels it.
    """
    done = carrying([waits], None)

    async def run() -> tuple[object, list[bool]]:
        WAITING.append(asyncio.Event())
        running = asyncio.ensure_future(
            made.environment.run(done, [argument(job("k1", "shop.wait@1"))])
        )
        await WAITING[-1].wait()
        if stop:
            made.environment.worker_shutdown()
        made.environment.cancel(details)
        ended = (await asyncio.gather(running, return_exceptions=True))[0]
        return ended, list(CANCELLED)

    return asyncio.run(run())


def test_a_job_of_a_kind_carried_gives_its_result_as_one_value(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A job of a kind that the worker carries gives its result as the activity's result.

    Scenario: a worker that carries `shop.order@1` is handed a job of it, whose work ends at once.

    Expected behavior:
    - the result is one value in plain JSON, the result that the work gave;
    - no heartbeat is sent, and the activity gives back what it gives.
    """
    made = activity(monkeypatch)

    given = attempted(made, [ORDER], argument(job("k1")))

    assert value(given) == {"slip_id": "k1o1"}
    assert (made.beats, made.completed) == ([], 0)


def test_the_job_is_read_with_the_deadline_that_temporal_keeps(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A job's deadline is the instant at which Temporal started its attempt, and its time.

    Scenario: a job is handed without `deadline` to an attempt that Temporal started at
    `STARTED`, with 30 seconds to run; the kind records the job that it is handed.

    Expected behavior:
    - the kind is handed the job, its deadline half a minute after the start, as the engine
      writes an instant.
    """
    made = activity(monkeypatch)
    recorded = Recorded()

    attempted(made, [recorded], argument(job("k1")))

    handed = EffectJob.model_validate({**job("k1"), "deadline": DEADLINE})
    assert recorded.handed == [(handed, None)]


@pytest.mark.parametrize("kind", ["shop.other@1", "shop.order@2"])
def test_a_job_of_a_kind_not_carried_is_given_nothing_back_and_said(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture, kind: str
) -> None:
    """A job of a kind that the worker does not carry is given nothing back for, and said.

    Scenario: a worker that carries `shop.order@1` is handed a job of another kind, or of
    another version of its kind.

    Expected behavior:
    - the activity gives nothing back, through Temporal's library, and sends no heartbeat;
    - it says so, naming the attempt by Temporal's ids alone.
    """
    made = activity(monkeypatch, kind)

    with pytest.raises(CompletedAsyncError):
        attempted(made, [ORDER], argument(job("k1", kind)))

    assert (made.beats, made.completed) == ([], 1)
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the job of the attempt at {NAMED_BY_TEMPORAL} is of a kind that the worker does "
            "not carry: it gives nothing back for the attempt"
        )
    ]


@pytest.mark.parametrize(
    ("given", "timeout"),
    [
        pytest.param((), 30, id="no-argument"),
        pytest.param((argument(job("k1")), argument(job("k2"))), 30, id="two-arguments"),
        pytest.param((argument(job("k1"), b"binary/plain"),), 30, id="not-json"),
        pytest.param(
            (RawValue(Payload(metadata={"encoding": b"json/plain"}, data=b"{")),), 30, id="cut"
        ),
        pytest.param(
            (RawValue(Payload(metadata={"encoding": b"json/plain"}, data=b"[]")),), 30, id="list"
        ),
        pytest.param((argument({"key": "k1"}),), 30, id="no-job"),
        pytest.param((argument(job("k1")),), None, id="no-time"),
        pytest.param((argument(job("k1", reads=[("desk", "/order_id")])),), 30, id="not-in-form"),
    ],
)
def test_a_job_that_cannot_be_read_is_given_nothing_back_and_the_worker_goes_on(
    monkeypatch: pytest.MonkeyPatch,
    caplog: pytest.LogCaptureFixture,
    given: tuple[RawValue, ...],
    timeout: float | None,
) -> None:
    """A job that the worker cannot read is to it one of a kind not carried (temporal §5).

    Scenario: a worker that carries `shop.order@1` is handed what is no job of worker §2: no
    argument or two, one of another encoding, text that is no JSON or no object, an object
    that is no job, a job whose attempt Temporal keeps no time for, or one not in form, as its
    read of a secret names no position that holds null; then the same activity is handed a job
    that it reads.

    Expected behavior:
    - the activity gives nothing back for the first, and sends no heartbeat;
    - it says so at error, naming the attempt by Temporal's ids alone;
    - it gives the second its result.
    """
    made = activity(monkeypatch, timeout=timeout)
    done = carrying([ORDER], None)

    async def run() -> tuple[object, RawValue]:
        first = await asyncio.gather(
            made.environment.run(done, list(given)), return_exceptions=True
        )
        made.environment.info = activity(monkeypatch).environment.info
        return first[0], await made.environment.run(done, [argument(job("k2"))])

    first, second = asyncio.run(run())

    assert isinstance(first, CompletedAsyncError)
    assert (made.beats, made.completed) == ([], 1)
    assert [(record.levelno, record.getMessage()) for record in caplog.records] == [
        (
            logging.ERROR,
            (
                f"the job of the attempt at {NAMED_BY_TEMPORAL} cannot be read: the worker gives "
                "nothing back for the attempt"
            ),
        )
    ]
    assert value(second) == {"slip_id": "k2o1"}


@pytest.mark.usefixtures("quick")
def test_the_work_sends_a_heartbeat_at_the_pace_of_a_beat(monkeypatch: pytest.MonkeyPatch) -> None:
    """While the work of an attempt runs, the activity sends a heartbeat at each beat's time.

    Scenario: a worker that carries `shop.beat@1`, whose work ends at the third heartbeat, at the
    tests' pace of a twentieth of a second, is handed a job of it; each wait of the activity for
    the work is recorded.

    Expected behavior:
    - the work ends with its result, after three heartbeats at least, each with no detail;
    - each wait for the work is the time of a beat;
    - a heartbeat follows each wait that the work outlasts, and none the last, which sees the
      work end.
    """
    made = activity(monkeypatch, "shop.beat@1")
    paced = Paced()
    monkeypatch.setattr(temporal_activity, "asyncio", paced)
    THIRD.append(asyncio.Event())
    recorded = made.environment.on_heartbeat

    def beat(*details: object) -> None:
        recorded(*details)
        if len(made.beats) == THIRD_BEAT:
            THIRD[-1].set()

    made.environment.on_heartbeat = beat

    given = attempted(made, [beats], argument(job("k1", "shop.beat@1")))

    assert value(given) == {"slip_id": "k1o1"}
    assert len(made.beats) >= THIRD_BEAT
    assert set(made.beats) == {0}
    assert set(paced.timeouts) == {carried.BEAT_SECONDS}
    assert len(made.beats) == len(paced.timeouts) - 1


def test_a_stop_with_work_in_hand_cancels_it_and_gives_nothing_back(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A stopped worker cancels the work in hand, waits for it, and gives nothing back for it.

    Scenario: the worker stops while the work of `shop.wait@1` waits, and Temporal's library
    cancels the activity for the stop; the work ends a twentieth of a second after its cancel.

    Expected behavior:
    - the work is cancelled, and has ended when the activity ends;
    - the activity gives nothing back, through Temporal's library, so that nothing reports the
      stop as the attempt's end;
    - the worker says so, naming the attempt by its run, its node and its tag's SHA-256.
    """
    made = activity(monkeypatch, "shop.wait@1")
    CANCELLED.clear()

    ended, seen = cancelled(made, ActivityCancellationDetails(worker_shutdown=True), stop=True)

    assert isinstance(ended, CompletedAsyncError)
    assert (seen, made.completed) == ([True], 1)
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the work of the attempt at {NAMED} is cancelled: the worker stopped, and gives "
            "nothing back for the attempt"
        )
    ]


@pytest.mark.parametrize(
    "details",
    [
        pytest.param(ActivityCancellationDetails(cancel_requested=True), id="asked"),
        pytest.param(ActivityCancellationDetails(not_found=True), id="not-found"),
        pytest.param(ActivityCancellationDetails(timed_out=True), id="timed-out"),
    ],
)
def test_a_cancel_of_temporal_s_own_ends_the_work_and_is_raised_as_it_came(
    monkeypatch: pytest.MonkeyPatch, details: ActivityCancellationDetails
) -> None:
    """A cancel of Temporal's own ends the work, and Temporal's library answers it (temporal §5).

    Scenario: while the work of `shop.wait@1` waits, Temporal cancels the activity as asked for,
    as one that it no longer has, or as one past its time, which its library counts itself; the
    work ends a twentieth of a second after its cancel.

    Expected behavior:
    - the work is cancelled, and has ended when the activity ends;
    - the activity ends cancelled, as it came, and gives nothing back of its own.
    """
    made = activity(monkeypatch, "shop.wait@1")
    CANCELLED.clear()

    ended, seen = cancelled(made, details, stop=False)

    assert isinstance(ended, asyncio.CancelledError)
    assert (seen, made.completed) == ([True], 0)


def test_work_cancelled_where_nobody_asked_fails_its_attempt_as_crashed(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """Work that ends cancelled from within fails its attempt as crashed (errors §3.1).

    Scenario: a worker that carries `shop.quit@1`, whose handler raises `CancelledError` itself,
    is handed a job of it.

    Expected behavior:
    - the activity fails as `attempt.crashed`, which another attempt may mend, with the message
      that the code ended cancelled unasked.
    """
    made = activity(monkeypatch, "shop.quit@1")

    with pytest.raises(FailureError) as failed:
        attempted(made, [quits], argument(job("k1", "shop.quit@1")))

    proto = failed.value.failure
    assert proto is not None
    assert (proto.application_failure_info.type, proto.message) == (
        "attempt.crashed",
        "The kind's code ended cancelled, which the worker did not ask for.",
    )
    assert not proto.application_failure_info.non_retryable


def test_temporal_s_worker_is_made_at_the_pace_of_a_beat_and_with_no_grace() -> None:
    """Temporal's worker for a queue holds the slots, beats at the worker's pace, and waits not.

    Scenario: the options of Temporal's worker are read for a queue and three slots.

    Expected behavior:
    - it asks on the queue, with the one activity and three slots at once;
    - its library sends a heartbeat at least as often as the worker beats, where the activity
      has a heartbeat's time and where it has none;
    - at a stop it cancels the work of each attempt at once.
    """
    done = carrying([ORDER], None)

    made = options("shop", done, 3)

    pace = timedelta(seconds=10)
    assert made == {
        "task_queue": "shop",
        "activities": [done],
        "max_concurrent_activities": 3,
        "max_heartbeat_throttle_interval": pace,
        "default_heartbeat_throttle_interval": pace,
        "graceful_shutdown_timeout": timedelta(0),
    }
