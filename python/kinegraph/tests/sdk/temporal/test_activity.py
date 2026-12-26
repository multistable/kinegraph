# SPDX-License-Identifier: Apache-2.0
"""The tests of the activity of a worker for the Temporal runner: what it does with each job.

Each runs the activity in Temporal's test environment, through `tests/aids/temporal.py`, and none
starts a server. `test_activity_crossed.py` holds what a failure crosses as.
"""

import asyncio
import logging
from datetime import timedelta
from pathlib import Path

import pytest
from jobs import NAMED, job
from pydantic import JsonValue
from shop import EXAMPLES, INVENTED, ORDER, Busy, Keyed, Order, Slip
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

from kinegraph import Example, Job, effect
from kinegraph.formats.runs.calls import EffectJob
from kinegraph.sdk.temporal.activity import carrying, options

# Set when the work of `shop.wait@1` has started, for the attempt that the test runs last, and
# each time that work is cancelled.
WAITING: list[asyncio.Event] = []
CANCELLED: list[bool] = []

# Set by the third heartbeat of the attempt that the test runs last, at which `shop.beat@1` ends.
THIRD: list[asyncio.Event] = []
THIRD_BEAT = 3

# The examples of the kinds that take the desk's key.
KEYED = [Example(Keyed(order_id="o1", key=INVENTED), Slip(slip_id="o1"))]


@effect("shop.wait@1", examples=EXAMPLES)
async def waits(job: Job, config: Order) -> Slip:
    """Wait until cancelled."""
    WAITING[-1].set()
    try:
        await asyncio.Event().wait()
    except asyncio.CancelledError:
        CANCELLED.append(True)
        raise
    return Slip(slip_id=job.key + config.order_id)


@effect("shop.quit@1", examples=EXAMPLES)
async def quits(_job: Job, _config: Order) -> Slip:
    """Raise `CancelledError` itself."""
    raise asyncio.CancelledError


@effect("shop.beat@1", examples=EXAMPLES)
async def beats(job: Job, config: Order) -> Slip:
    """End at the third heartbeat."""
    await THIRD[-1].wait()
    return Slip(slip_id=job.key + config.order_id)


@effect("shop.echo@1", examples=KEYED)
async def echoes(_job: Job, config: Keyed) -> Slip:
    """Give the desk's key back."""
    return Slip(slip_id=config.key)


@effect("shop.refuse@1", examples=KEYED, failures=[Busy])
async def refuses(_job: Job, config: Keyed) -> Slip:
    """Fail as busy, saying the desk's key."""
    message = f"the desk {config.key} is busy"
    raise Busy(message, retryable=True)


class Recorded:
    """A kind carried that records each job that it is handed, and gives a result of null."""

    kind = "shop.order"
    version = "1"

    def __init__(self) -> None:
        """Holds no job yet."""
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


def cancelled(made: Activity, details: ActivityCancellationDetails, *, stop: bool) -> object:
    """Returns what the activity ends with where its work, of `shop.wait@1`, is cancelled.

    Where `stop` holds, the worker stops first, as Temporal's library tells an activity of it
    before it cancels it.
    """
    done = carrying([waits], None)

    async def run() -> object:
        WAITING.append(asyncio.Event())
        running = asyncio.ensure_future(
            made.environment.run(done, [argument(job("k1", "shop.wait@1"))])
        )
        await WAITING[-1].wait()
        if stop:
            made.environment.worker_shutdown()
        made.environment.cancel(details)
        return (await asyncio.gather(running, return_exceptions=True))[0]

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
    tests' pace of a twentieth of a second, is handed a job of it.

    Expected behavior:
    - the work ends with its result, after three heartbeats at least, each with no detail.
    """
    made = activity(monkeypatch, "shop.beat@1")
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


def test_a_stop_with_work_in_hand_cancels_it_and_gives_nothing_back(
    monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    """A stopped worker cancels the work in hand, waits for it, and gives nothing back for it.

    Scenario: the worker stops while the work of `shop.wait@1` waits, and Temporal's library
    cancels the activity for the stop.

    Expected behavior:
    - the work is cancelled;
    - the activity gives nothing back, through Temporal's library, so that nothing reports the
      stop as the attempt's end;
    - the worker says so, naming the attempt by its run, its node and its tag's SHA-256.
    """
    made = activity(monkeypatch, "shop.wait@1")
    CANCELLED.clear()

    ended = cancelled(made, ActivityCancellationDetails(worker_shutdown=True), stop=True)

    assert isinstance(ended, CompletedAsyncError)
    assert (CANCELLED, made.completed) == ([True], 1)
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
    as one that it no longer has, or as one past its time, which its library counts itself.

    Expected behavior:
    - the work is cancelled;
    - the activity ends cancelled, as it came, and gives nothing back of its own.
    """
    made = activity(monkeypatch, "shop.wait@1")
    CANCELLED.clear()

    ended = cancelled(made, details, stop=False)

    assert isinstance(ended, asyncio.CancelledError)
    assert (CANCELLED, made.completed) == ([True], 0)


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


def keyed(tmp_path: Path, kind: str) -> RawValue:
    """Returns the argument of a job of a kind whose configuration's key is the desk's secret.

    The secret's file stands under the folder given, and holds the invented key.
    """
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "desk").write_text(INVENTED, encoding="utf-8")
    config: dict[str, JsonValue] = {"order_id": "o1", "key": None}
    return argument(job("k1", kind, config=config, reads=[("desk", "/key")]))


def test_a_secret_s_value_is_withheld_from_the_result_that_crosses(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """A secret's value that an attempt was given crosses in its result withheld (worker §2).

    Scenario: the desk's key is read from the folder of secrets into a job of a kind that gives
    it back as its result.

    Expected behavior:
    - the result holds `[withheld]` where the key stood.
    """
    made = activity(monkeypatch, "shop.echo@1")

    given = attempted(made, [echoes], keyed(tmp_path, "shop.echo@1"), secrets=tmp_path)

    assert value(given) == {"slip_id": "[withheld]"}


def test_a_secret_s_value_is_withheld_from_the_failure_that_crosses(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """A secret's value that an attempt was given crosses in its failure withheld (worker §2).

    Scenario: the desk's key is read from the folder of secrets into a job of a kind that says it
    in the message of its failure.

    Expected behavior:
    - the failure's message holds `[withheld]` where the key stood, and the key nowhere;
    - the failure's text, which Temporal's library writes in its log, is the attempt's run, node
      and tag's SHA-256 alone.
    """
    made = activity(monkeypatch, "shop.refuse@1")

    with pytest.raises(FailureError) as failed:
        attempted(made, [refuses], keyed(tmp_path, "shop.refuse@1"), secrets=tmp_path)

    assert failed.value.failure is not None
    assert failed.value.failure.message == "the desk [withheld] is busy"
    assert INVENTED not in str(failed.value.failure)
    assert str(failed.value) == NAMED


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
