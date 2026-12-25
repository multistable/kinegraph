# SPDX-License-Identifier: Apache-2.0
"""How a worker takes jobs, beats for their attempts and settles them, against the test server.

What its program gives where it is asked for its manifests is in `test_worker.py`, and how a
signal stops it in `test_worker_stopped.py`. Each worker here ends where the test server refuses a
`take` for good.
"""

import asyncio
import itertools
import time
from http.server import BaseHTTPRequestHandler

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
    late,
    problem,
    raw,
)
from jobs import ENDING, NAMED, beat, by_call, calls, instant, job, jobs, take
from pydantic import JsonValue
from shop import EXAMPLES, ORDER, Order, Slip

from kinegraph import Effect, Job, NotServed, Worker, effect, serving

# The first wait before a refused call is asked again, as the tests make it.
FIRST_WAIT = 0.01

# What each test's work did.
STARTED: list[str] = []
CANCELLED: list[str] = []
ENDED: list[float] = []

# Whether each attempt of `pairs` had another beside it.
TOGETHER: list[bool] = []


@effect("shop.wait@1", examples=EXAMPLES)
async def waits(job: Job, config: Order) -> Slip:
    """Wait for the desk, which never answers, and end a tenth of a second after a cancel."""
    STARTED.append(job.key)
    try:
        await asyncio.Event().wait()
    except asyncio.CancelledError:
        CANCELLED.append(job.key)
        await asyncio.sleep(0.1)
        ENDED.append(time.monotonic())
        raise
    return Slip(slip_id=config.order_id)


@effect("shop.pair@1", examples=EXAMPLES)
async def pairs(job: Job, config: Order) -> Slip:
    """Wait, for a second at most, until a second attempt has started beside this one."""
    STARTED.append(job.key)
    for _ in range(100):
        if len(STARTED) > 1:
            break
        await asyncio.sleep(0.01)
    TOGETHER.append(len(STARTED) > 1)
    return Slip(slip_id=job.key + config.order_id)


@effect("shop.quit@1", examples=EXAMPLES)
async def quits(_job: Job, _config: Order) -> Slip:
    """Give up the order, as code that is cancelled from within does."""
    raise asyncio.CancelledError


# The most that a `take` asked at once may come after the one before it, in seconds.
AT_ONCE = 0.5

# A key of a result that a violation's place names, which no line of the worker may hold.
DATA_KEY = "a-key-of-the-data"

# The refusal of a call of the worker's as `forbidden`, which names the permission `work`.
FORBIDDEN = answered(403, problem(403, "refused", "forbidden", permission="work"), PROBLEM)

# The refusal of a call of the worker's as `internal_error`, a fault of the server's own.
FAULTED = answered(500, problem(500, "generic", "internal_error"), PROBLEM)


@pytest.fixture(autouse=True)
def quick(monkeypatch: pytest.MonkeyPatch) -> None:
    """Makes a worker's beats and waits short, and starts its program with no argument."""
    monkeypatch.setattr(serving, "_BEAT_SECONDS", 0.05)
    monkeypatch.setattr(serving, "_FIRST_WAIT", FIRST_WAIT)
    monkeypatch.setattr(serving, "_LAST_WAIT", 0.02)
    monkeypatch.setattr("sys.argv", ["worker"])
    for listed in (STARTED, CANCELLED, ENDED, TOGETHER):
        listed.clear()


def served(desk: Desk, *carried: Effect[Order, Slip], max_jobs: int = 1) -> NotServed:
    """Runs a worker against the test server until it is refused for good, and returns why."""
    with pytest.raises(NotServed) as ended:
        Worker(carried or [ORDER], server=desk.address, space="shop", max_jobs=max_jobs).run()
    return ended.value


@pytest.mark.parametrize(
    ("reply", "said"),
    [
        pytest.param({"verdict": "accepted"}, [], id="accepted"),
        pytest.param({"verdict": "ended"}, [], id="ended"),
        pytest.param({"verdict": "unknown"}, [], id="unknown"),
        pytest.param(
            {
                "verdict": "violated",
                "violation": {
                    "at": f"/by_line/{DATA_KEY}",
                    "expected": "a text",
                    "found": "number",
                },
            },
            [
                (
                    f"the settlement of the attempt at {NAMED} did not pass, and the attempt "
                    "failed: a text expected, and number found"
                )
            ],
            id="violated",
        ),
    ],
)
def test_a_job_is_taken_done_and_settled(
    desk: Desk, reply: JsonValue, said: list[str], caplog: pytest.LogCaptureFixture
) -> None:
    """A worker asks for jobs of its kinds, does an attempt at each, and settles it.

    Scenario: a worker that carries `shop.order@1` is handed one job, and the settlement is
    answered `accepted`, `ended`, `unknown` and `violated` in turn, the violation at a place that
    names a key of the result; the next `take` is refused for good.

    Expected behavior:
    - the `take` names the host, an empty build, the kinds, one job, and a hold of 60 seconds;
    - the attempt is settled with what the handler gave, under the job's key and attempt;
    - a settlement that did not pass is said, with what its violation expected and found but not
      its place, whose steps can be keys of the result, and the others are not said;
    - the worker takes again, and ends with the refusal, carried whole.
    """
    settled = answered(200, reply)
    desk.replies += by_call(take=[jobs(job("k1")), ENDING], settle=[settled])

    ended = served(desk)

    result = {"protocol": 1, "key": "k1", "attempt": 1, "result": {"slip_id": "k1o1"}}
    assert calls(desk) == [take(), ("settle", result), take()]
    messages = [record.getMessage() for record in caplog.records]
    assert messages == said
    assert not any(DATA_KEY in message for message in messages)
    details = {"at": "", "expected": "a take", "found": "object"}
    assert (ended.code, ended.reason, ended.details) == ("invalid_input", "malformed", details)
    assert ended.fix == "The malformed fix."
    assert str(ended) == "The malformed title. The malformed fix."


@pytest.mark.parametrize(
    ("verdict", "said"),
    [
        ("stop", "`stop`"),
        ("unknown", "`unknown`"),
        ("pause", "`pause`, a verdict that this build does not know"),
    ],
)
def test_an_attempt_that_its_beat_ends_is_cancelled_and_holds_its_slot_until_its_work_ends(
    desk: Desk, verdict: str, said: str, caplog: pytest.LogCaptureFixture
) -> None:
    """A beat answered `stop`, `unknown` or a verdict that is not known cancels the work.

    Scenario: a worker of one slot is handed a job whose work waits, its first beat is answered
    `go_on` and its second `stop`, then `unknown`, then `pause`, which a later build may add; the
    work takes a tenth of a second to end once cancelled.

    Expected behavior:
    - the worker beats for the attempt by its key and number, and settles nothing (worker §3);
    - the work is cancelled once, and the worker says why, of `pause` that this build does not
      know it;
    - the next `take` is asked only once the work has ended.
    """
    ended = answered(200, {"verdict": verdict})
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1")), ENDING], beat=[GO_ON, ended])

    served(desk, waits)

    assert calls(desk) == [take(1, 60, "shop.wait@1"), beat(), beat(), take(1, 60, "shop.wait@1")]
    assert CANCELLED == ["k1"]
    assert [record.getMessage() for record in caplog.records] == [
        f"the work of the attempt at {NAMED} is cancelled: its beat was answered {said}"
    ]
    assert desk.asked[-1].at >= ENDED[0]


def test_an_attempt_past_its_deadline_is_cancelled(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """The work of an attempt whose deadline passes is cancelled, and it settles nothing.

    Scenario: a worker is handed a job whose work waits, with a deadline a fifth of a second after
    it is handed out, and each beat is answered `go_on`; the `take` is answered a fifth of a second
    late, as on a busy machine.

    Expected behavior:
    - nothing is settled, and the work is cancelled once, for its deadline.
    """

    def handed_out(clerk: BaseHTTPRequestHandler) -> None:
        jobs(job("k1", "shop.wait@1", instant(0.2)))(clerk)

    go_on = [GO_ON] * 40
    desk.replies += by_call(take=[late(0.2, handed_out), ENDING], beat=go_on)

    served(desk, waits)

    assert "settle" not in {name for name, _ in calls(desk)}
    assert CANCELLED == ["k1"]
    assert [record.getMessage() for record in caplog.records] == [
        f"the work of the attempt at {NAMED} is cancelled: its deadline passed"
    ]


def test_a_worker_of_two_slots_takes_two_jobs_and_does_them_at_once(desk: Desk) -> None:
    """A worker asks for as many jobs as it has free slots, and does their attempts side by side.

    Scenario: a worker of two slots is handed two jobs at once, whose work each ends once two
    have started, and its next `take` is refused for good once both are settled.

    Expected behavior:
    - its first `take` asks for two jobs;
    - both attempts start before either ends, and each is settled.
    """
    settled = [ACCEPTED] * 2
    handed = jobs(job("k1", "shop.pair@1"), job("k2", "shop.pair@1"))
    desk.replies += by_call(take=[handed, after("settle", 2, ENDING)], settle=settled)

    served(desk, pairs, max_jobs=2)

    asked = calls(desk)
    assert asked[0] == take(2, 60, "shop.pair@1")
    settles = [name for name, _ in asked].count("settle")
    assert (sorted(STARTED), TOGETHER, settles) == (["k1", "k2"], [True, True], 2)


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

    served(desk)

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

    served(desk)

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

    served(desk)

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

    served(desk)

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

    ended = served(desk)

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

    ended = served(desk)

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


def test_a_job_of_a_kind_that_the_worker_does_not_carry_is_said_and_not_settled(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A job of a kind that the worker does not carry is left to end as lost, and said.

    Scenario: a worker that carries `shop.order@1` is handed a job of `shop.other@1`, of
    another kind, and one of `shop.order@2`, of another version.

    Expected behavior:
    - it neither beats for them nor settles them, and takes again;
    - it says so of each, naming the attempt by its run, its node and its tag's SHA-256 alone.
    """
    handed = jobs(job("k1", "shop.other@1"), job("k2", "shop.order@2"))
    desk.replies += by_call(take=[handed, ENDING])

    served(desk)

    assert calls(desk) == [take(), take()]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the job of the attempt at {NAMED} is of a kind that the worker does not carry: it "
            "settles nothing, and its attempt ends as lost"
        )
    ] * 2


def test_work_cancelled_where_the_worker_did_not_ask_fails_its_attempt_as_crashed(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """Work that ends cancelled from within fails its attempt as crashed (errors §3.1).

    Scenario: a worker that carries `shop.quit@1`, whose handler raises `CancelledError` itself,
    is handed a job; its settlement is answered `accepted`, and the next `take` is refused.

    Expected behavior:
    - the attempt is settled as `attempt.crashed`, which another attempt may mend, with a
      message that says the code ended cancelled unasked;
    - the worker says so, and takes again.
    """
    desk.replies += by_call(take=[jobs(job("k1", "shop.quit@1")), ENDING], settle=[ACCEPTED])

    served(desk, quits)

    message = "The kind's code ended cancelled, which the worker did not ask for."
    failure = {"type": "attempt.crashed", "message": message, "retryable": True}
    settled = ("settle", {"protocol": 1, "key": "k1", "attempt": 1, "failure": failure})
    assert calls(desk) == [take(1, 60, "shop.quit@1"), settled, take(1, 60, "shop.quit@1")]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the work of the attempt at {NAMED} ended cancelled, which the worker did not ask "
            "for: the attempt fails as `attempt.crashed`"
        )
    ]
