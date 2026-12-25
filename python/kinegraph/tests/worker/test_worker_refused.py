# SPDX-License-Identifier: Apache-2.0
"""How a worker asks a refused call again, and which refusals end it, against the test server.

How it takes jobs, beats for their attempts and settles them is in `test_worker_served.py`. Each
worker here ends where the test server refuses a `take` for good: what a `beat` or a `settle`
meets ends its attempt alone.
"""

import asyncio
import itertools

import pytest
from desk import (
    ACCEPTED,
    GO_ON,
    PROBLEM,
    UNAVAILABLE,
    Desk,
    Reply,
    after,
    answered,
    problem,
    raw,
)
from jobs import ENDING, FIRST_WAIT, NAMED, by_call, calls, job, jobs, served, take
from pydantic import JsonValue
from shop import EXAMPLES, ORDER, Order, Slip

from kinegraph import Effect, Job, effect, serving

# Each worker here beats and asks a refused call again at the tests' quick pace.
pytestmark = pytest.mark.usefixtures("quick")

# The keys of the jobs whose work was cancelled.
CANCELLED: list[str] = []

# The most that a `take` asked at once may come after the one before it, in seconds.
AT_ONCE = 0.5

# The refusal of a call of the worker's as `forbidden`, which names the permission `work`.
FORBIDDEN = answered(403, problem(403, "refused", "forbidden", permission="work"), PROBLEM)

# The refusal of a call of the worker's as `internal_error`, a fault of the server's own.
FAULTED = answered(500, problem(500, "generic", "internal_error"), PROBLEM)


@effect("shop.wait@1", examples=EXAMPLES)
async def waits(job: Job, config: Order) -> Slip:
    """Wait for the desk, which never answers, and record that the work was cancelled."""
    try:
        await asyncio.Event().wait()
    except asyncio.CancelledError:
        CANCELLED.append(job.key)
        raise
    return Slip(slip_id=config.order_id)


@pytest.fixture(autouse=True)
def cleared() -> None:
    """Forgets the work that an earlier test cancelled."""
    CANCELLED.clear()


def test_a_take_that_the_server_has_no_room_for_is_asked_at_once_without_a_hold(
    desk: Desk,
) -> None:
    """A `take` refused as `unavailable` is asked at once holding nothing open, then held again.

    Scenario: a worker's first `take` is refused as `unavailable`, with a wait of one second; the
    next is answered with no job.

    Expected behavior:
    - the second `take` asks for no hold, at once: within half a second of the first;
    - the third holds again, once the refusal's second has passed.
    """
    unavailable = answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", "1"))
    desk.replies += by_call(take=[unavailable, jobs(), ENDING])

    served(desk, ORDER)

    assert calls(desk) == [take(), take(1, 0), take()]
    at = [asked.at for asked in desk.asked]
    assert at[1] - at[0] < AT_ONCE
    assert at[2] - at[0] >= 1


def test_a_take_that_holds_nothing_and_is_refused_as_unavailable_waits_as_any_refusal(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """One `take` that holds nothing is asked for each `unavailable` of one that holds (worker §5).

    Scenario: a worker's first `take` is refused as `unavailable`, with no wait given, and so is
    the one that it asks at once holding nothing; then one is answered with no job.

    Expected behavior:
    - the second `take` holds nothing, at once, and the third holds nothing, after the first wait;
    - the worker says once that it waits, and once that the call is answered again;
    - the fourth holds again.
    """
    unavailable = answered(503, UNAVAILABLE, PROBLEM)
    desk.replies += by_call(take=[unavailable, unavailable, jobs(), ENDING])

    served(desk, ORDER)

    assert calls(desk) == [take(), take(1, 0), take(1, 0), take()]
    at = [asked.at for asked in desk.asked]
    assert at[1] - at[0] < AT_ONCE
    assert at[2] - at[1] >= FIRST_WAIT
    assert [record.getMessage() for record in caplog.records] == [
        (
            "`take` is refused as `unavailable`: asking again after 0.01 seconds, and again until "
            "it is answered"
        ),
        "`take` is answered again, after 1 refusal",
    ]


def test_a_take_said_to_wait_is_said_answered_once_across_the_take_asked_at_once(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A `take` that the worker said it waits for is said answered once, though it held nothing.

    Scenario: a worker's first `take` gets no reply; the second is refused as `unavailable`; the
    one asked at once holding nothing is answered with no job; the next `take` gets no reply, and
    the one after it is answered with no job.

    Expected behavior:
    - the worker says once that it waits, and once that it is answered, after the two refusals
      from the one that it said; then the count starts again, and the next wait is said anew.
    """
    unavailable = answered(503, UNAVAILABLE, PROBLEM)
    desk.replies += by_call(take=[raw(b""), unavailable, jobs(), raw(b""), jobs(), ENDING])

    served(desk, ORDER)

    assert calls(desk) == [take(), take(), take(1, 0), take(), take(), take()]
    waits = (
        "`take` is refused as `server_unreachable`: asking again after 0.01 seconds, and again "
        "until it is answered"
    )
    assert [record.getMessage() for record in caplog.records] == [
        waits,
        "`take` is answered again, after 2 refusals",
        waits,
        "`take` is answered again, after 1 refusal",
    ]


@pytest.mark.parametrize(
    ("refusal", "reason"),
    [
        pytest.param(
            answered(503, problem(503, "transient", "keys_unavailable"), PROBLEM),
            "keys_unavailable",
            id="transient",
        ),
        pytest.param(raw(b""), "server_unreachable", id="no-reply"),
        pytest.param(
            answered(401, problem(401, "unauthenticated", "unauthenticated"), PROBLEM),
            "unauthenticated",
            id="unauthenticated",
        ),
    ],
)
def test_a_refusal_that_asking_again_may_mend_is_asked_again_after_a_wait(
    desk: Desk, refusal: Reply, reason: str, caplog: pytest.LogCaptureFixture
) -> None:
    """A call refused as `transient` or `unauthenticated`, or with no reply, is asked again.

    Scenario: a worker's `take` is refused three times in one way, with no wait given, and then
    answered with no job.

    Expected behavior:
    - the `take` is asked again after each, the waits doubling from the first, as far as the last;
    - the worker says once that it waits, and once that the call is answered again.
    """
    desk.replies += by_call(take=[refusal] * 3 + [jobs(), ENDING])

    served(desk, ORDER)

    assert calls(desk) == [take()] * 5
    gaps = [later.at - earlier.at for earlier, later in itertools.pairwise(desk.asked[:4])]
    assert [gap >= wait for gap, wait in zip(gaps, [0.01, 0.02, 0.02], strict=True)] == [True] * 3
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"`take` is refused as `{reason}`: asking again after 0.01 seconds, and again until "
            "it is answered"
        ),
        "`take` is answered again, after 3 refusals",
    ]


@pytest.mark.parametrize(
    ("status", "code", "reason", "details"),
    [
        pytest.param(404, "not_found", "not_found", {}, id="not_found"),
        pytest.param(403, "refused", "forbidden", {"permission": "work"}, id="refused"),
        pytest.param(415, "invalid_input", "unsupported_media_type", {}, id="invalid_input"),
        pytest.param(500, "generic", "internal_error", {}, id="generic"),
    ],
)
def test_a_refusal_that_asking_again_does_not_mend_ends_the_worker(
    desk: Desk, status: int, code: str, reason: str, details: dict[str, JsonValue]
) -> None:
    """A call refused as `not_found`, `refused`, `invalid_input` or `generic` ends `run()`.

    Scenario: a worker's first `take` is refused with a problem of each of the four classes.

    Expected behavior:
    - `run()` raises `NotServed`, with the problem's class and reason, after one `take`.
    """
    desk.replies.append(answered(status, problem(status, code, reason, **details), PROBLEM))

    ended = served(desk, ORDER)

    assert (ended.code, ended.reason, len(desk.asked)) == (code, reason, 1)


def settled(key: str) -> tuple[str, JsonValue]:
    """Returns the settlement of the first attempt at the job of the key given, with its slip."""
    return ("settle", {"protocol": 1, "key": key, "attempt": 1, "result": {"slip_id": key + "o1"}})


def test_a_settlement_refused_for_good_ends_nothing_but_its_attempt(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A settlement refused for good ends nothing but its attempt (worker §3).

    Nothing more is done for the attempt, as for `accepted`, and the worker takes its next job and
    settles it.

    Scenario: a worker of one slot is handed a job, whose settlement is refused as `forbidden`; it
    is then handed a second job, whose settlement is accepted, and the `take` after it is refused
    for good.

    Expected behavior:
    - the worker settles both jobs, takes again after each, and ends with the refusal of its last
      `take`;
    - it says once that the first settlement was refused for good, by its reason and its class.
    """
    desk.replies += by_call(
        take=[jobs(job("k1")), jobs(job("k2")), ENDING], settle=[FORBIDDEN, ACCEPTED]
    )

    ended = served(desk, ORDER)

    assert ended.reason == "malformed"
    asked = calls(desk)
    assert [name for name, _ in asked] == ["take", "settle", "take", "settle", "take"]
    assert [called for called in asked if called[0] == "settle"] == [settled("k1"), settled("k2")]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the settlement of the attempt at {NAMED} was refused for good, as `forbidden` of "
            "the class `refused`: nothing more is done for the attempt"
        )
    ]


def test_a_beat_refused_for_good_cancels_the_work_and_the_worker_goes_on(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A beat refused for good cancels the work of its attempt alone, as `stop` does (worker §3).

    Scenario: a worker's attempt waits, and its first beat is refused as `forbidden`; the next
    `take` is refused for good.

    Expected behavior:
    - the work is cancelled once, nothing is settled, and the worker says that its beat was refused
      for good, by its reason and its class;
    - the worker takes again, and ends with the refusal of that `take`.
    """
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1")), ENDING], beat=[FORBIDDEN])

    ended = served(desk, waits)

    assert (ended.reason, CANCELLED) == ("malformed", ["k1"])
    assert [name for name, _ in calls(desk)] == ["take", "beat", "take"]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the work of the attempt at {NAMED} is cancelled: its beat was refused for good, as "
            "`forbidden` of the class `refused`"
        )
    ]


def once_said(caplog: pytest.LogCaptureFixture, text: str) -> Effect[Order, Slip]:
    """Returns `shop.after@1`, whose work ends once the worker has said a line holding the text.

    The work waits for two seconds at most, and gives a slip of the job's key.
    """

    @effect("shop.after@1", examples=EXAMPLES)
    async def follows(job: Job, config: Order) -> Slip:
        """Wait until the worker has said a line that holds the text, for two seconds at most."""
        for _ in range(200):
            if any(text in record.getMessage() for record in caplog.records):
                break
            await asyncio.sleep(0.01)
        return Slip(slip_id=job.key + config.order_id)

    return follows


def test_a_settlement_refused_as_a_fault_of_the_servers_leaves_the_other_attempt_to_settle(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A settlement refused as a fault of the server's own ends its attempt alone.

    The work of another attempt that the worker holds goes on and is settled, and the worker takes
    again.

    Scenario: a worker of two slots is handed two jobs at once: `k1` of `shop.order@1`, whose
    settlement is refused as `internal_error`, and `k2`, whose work ends once the worker has said
    so; `k2`'s settlement is accepted, each beat is answered `go_on`, and the next `take` is
    refused for good once both are settled.

    Expected behavior:
    - `k1` and then `k2` is settled, and the worker asks a `take` for the slot that `k1` freed;
    - the worker says once that `k1`'s settlement was refused for good, and cancels no work.
    """
    handed = jobs(job("k1"), job("k2", "shop.after@1"))
    desk.replies += by_call(
        take=[handed, after("settle", 2, ENDING)], settle=[FAULTED, ACCEPTED], beat=[GO_ON] * 40
    )

    ended = served(desk, once_said(caplog, "settlement of the attempt"), ORDER, max_jobs=2)

    assert ended.reason == "malformed"
    asked = calls(desk)
    assert [called for called in asked if called[0] == "settle"] == [settled("k1"), settled("k2")]
    kinds = ("shop.after@1", "shop.order@1")
    assert [called for called in asked if called[0] == "take"] == [
        take(2, 60, *kinds),
        take(1, 60, *kinds),
    ]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the settlement of the attempt at {NAMED} was refused for good, as `internal_error` "
            "of the class `generic`: nothing more is done for the attempt"
        )
    ]


def test_a_beat_refused_as_a_fault_of_the_servers_leaves_the_other_attempt_to_settle(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A beat refused as a fault of the server's own ends its attempt alone.

    The work of another attempt that the worker holds goes on and is settled, and the worker takes
    again.

    Scenario: a worker of two slots is handed two jobs at once, whose work each ends once the
    worker has said that the work of an attempt is cancelled; the first beat that either asks is
    refused as `internal_error`, every other is answered `go_on`, the one settlement is accepted,
    and the next `take` is refused for good once it is.

    Expected behavior:
    - the work of one attempt is cancelled, and the worker says so once, for its beat;
    - the other is settled, and the worker asks a `take` for the slot that the first freed.
    """
    handed = jobs(job("k1", "shop.after@1"), job("k2", "shop.after@1"))
    desk.replies += by_call(
        take=[handed, after("settle", 1, ENDING)],
        settle=[ACCEPTED],
        beat=[FAULTED] + [GO_ON] * 40,
    )

    ended = served(desk, once_said(caplog, "is cancelled"), max_jobs=2)

    assert ended.reason == "malformed"
    asked = calls(desk)
    assert [name for name, _ in asked].count("settle") == 1
    assert [called for called in asked if called[0] == "take"] == [
        take(2, 60, "shop.after@1"),
        take(1, 60, "shop.after@1"),
    ]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the work of the attempt at {NAMED} is cancelled: its beat was refused for good, as "
            "`internal_error` of the class `generic`"
        )
    ]


@effect("shop.brief@1", examples=EXAMPLES)
async def briefly(job: Job, config: Order) -> Slip:
    """End a tenth of a second after the work starts."""
    await asyncio.sleep(0.1)
    return Slip(slip_id=job.key + config.order_id)


def test_a_beat_refused_for_good_after_the_work_ended_settles_nothing_and_says_so(
    desk: Desk, caplog: pytest.LogCaptureFixture, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A beat refused for good after the work ended, while it was asked, leaves nothing to cancel.

    The attempt settles nothing, as for `stop`, and the worker says so once.

    Scenario: a worker that carries `shop.brief@1`, whose work ends a tenth of a second after it
    starts, beats every twentieth of a second and waits half a second after a refusal that asking
    again may mend; its first beat gets no reply, so the work ends while the beat waits, and the
    beat asked again is refused as `forbidden`; the next `take` is refused for good.

    Expected behavior:
    - the worker beats twice, settles nothing, and takes again;
    - it says that it asks the beat again, and then that the attempt settles nothing since its
      beat was refused for good, by its reason and its class.
    """
    monkeypatch.setattr(serving, "_FIRST_WAIT", 0.5)
    monkeypatch.setattr(serving, "_LAST_WAIT", 0.5)
    handed = jobs(job("k1", "shop.brief@1"))
    desk.replies += by_call(take=[handed, ENDING], beat=[raw(b""), FORBIDDEN])

    ended = served(desk, briefly)

    assert ended.reason == "malformed"
    assert [name for name, _ in calls(desk)] == ["take", "beat", "beat", "take"]
    assert [record.getMessage() for record in caplog.records] == [
        (
            "`beat` is refused as `server_unreachable`: asking again after 0.5 seconds, and "
            "again until it is answered"
        ),
        (
            f"the attempt at {NAMED} settles nothing: its beat was refused for good, as "
            "`forbidden` of the class `refused`"
        ),
    ]
