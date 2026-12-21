# SPDX-License-Identifier: Apache-2.0
"""How a worker takes jobs, beats for their attempts and settles them, against the test server.

What its program gives where it is asked for its manifests is in `test_worker.py`. Each worker
here ends where the test server refuses a `take` for good, or where it is stopped by a signal.
"""

import asyncio
import itertools
import os
import signal
import socket
import threading
import time
from collections.abc import Iterator
from datetime import UTC, datetime, timedelta
from http.server import BaseHTTPRequestHandler

import pytest
from desk import Desk, Reply, answered, late, raw, serving
from pydantic import JsonValue
from shop import EXAMPLES, Order, Slip, plain

from kinegraph import Effect, Job, NotServed, Worker, effect, worker

# What every refusal of the test server sends beside its problem.
PROBLEM = ("Content-Type", "application/problem+json")

# The kinds that the workers carry, and what each test's work did.
ORDER = effect("shop.order@1", examples=EXAMPLES)(plain)
STARTED: list[str] = []
CANCELLED: list[str] = []
ENDED: list[float] = []

# Whether each attempt of `pairs` had another beside it.
TOGETHER: list[bool] = []

# When the test server was asked each call, in order.
ASKED_AT: list[float] = []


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


def problem(status: int, code: str, reason: str) -> JsonValue:
    """Returns a server's problem of a class and a reason."""
    return {
        "type": f"/v1/reasons/{reason}",
        "status": status,
        "title": f"The {reason} title.",
        "code": code,
        "reason": reason,
        "details": {},
        "fix": f"The {reason} fix.",
    }


# The refusal of a `take` that ends each test's worker.
ENDING = answered(400, problem(400, "invalid_input", "malformed"), PROBLEM)


def instant(seconds: float) -> str:
    """Returns the instant that is the seconds given away, as a job's deadline is written."""
    return (datetime.now(UTC) + timedelta(seconds=seconds)).isoformat().replace("+00:00", "Z")


def job(key: str, kind: str = "shop.order@1", deadline: str | None = None) -> JsonValue:
    """Returns the first attempt at a job of a kind, whose deadline is half a minute away."""
    name, version = kind.split("@")
    return {
        "key": key,
        "attempt": 1,
        "kind": name,
        "version": version,
        "run": "r1",
        "node": "n1",
        "tag": "t1",
        "space": "shop",
        "given": {"config": {"order_id": "o1"}},
        "secrets": [],
        "deadline": deadline or instant(30),
        "trace": f"00-{'1' * 32}-{'2' * 16}-01",
    }


def jobs(*handed: JsonValue) -> Reply:
    """Returns the reply to a `take` that hands out the jobs given."""
    return answered(200, {"jobs": list(handed)})


def by_call(**replies: list[Reply]) -> list[Reply]:
    """Returns the test server's replies that answer each call with the next reply given for it."""

    def reply(handler: BaseHTTPRequestHandler) -> None:
        ASKED_AT.append(time.monotonic())
        replies[handler.path.rsplit("/", 1)[1]].pop(0)(handler)

    return [reply] * sum(len(given) for given in replies.values())


def calls(desk: Desk) -> list[tuple[str, JsonValue]]:
    """Returns each call that the test server was asked, by its name and its body."""
    return [(asked.path.rsplit("/", 1)[1], asked.body) for asked in desk.asked]


def take(max_jobs: int = 1, wait_seconds: int = 60, *kinds: str) -> tuple[str, JsonValue]:
    """Returns a `take` as a worker that carries the kinds given, or `shop.order@1`, asks it."""
    body: JsonValue = {
        "protocol": 1,
        "name": socket.gethostname(),
        "build": "",
        "kinds": list(kinds or ["shop.order@1"]),
        "max_jobs": max_jobs,
        "wait_seconds": wait_seconds,
    }
    return ("take", body)


BEAT = ("beat", {"protocol": 1, "key": "k1", "attempt": 1})


@pytest.fixture
def desk() -> Iterator[Desk]:
    """Serves the test server for the test's length."""
    yield from serving(None)


@pytest.fixture(autouse=True)
def quick(monkeypatch: pytest.MonkeyPatch) -> None:
    """Makes a worker's beats and waits short, and starts its program with no argument."""
    monkeypatch.setattr(worker, "_BEAT_SECONDS", 0.05)
    monkeypatch.setattr(worker, "_FIRST_WAIT", 0.01)
    monkeypatch.setattr(worker, "_LAST_WAIT", 0.02)
    monkeypatch.setattr("sys.argv", ["worker"])
    for listed in (STARTED, CANCELLED, ENDED, TOGETHER, ASKED_AT):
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
                "violation": {"at": "/slip_id", "expected": "a text", "found": "number"},
            },
            [
                (
                    "the settlement of attempt 1 at `k1` did not pass, and the attempt failed: a "
                    "text at `/slip_id`, and number found"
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
    answered `accepted`, `ended`, `unknown` and `violated` in turn; the next `take` is refused for
    good.

    Expected behavior:
    - the `take` names the host, an empty build, the kinds, one job, and a hold of 60 seconds;
    - the attempt is settled with what the handler gave, under the job's key and attempt;
    - a settlement that did not pass is said, with its violation, and the others are not;
    - the worker takes again, and ends with the refusal, carried whole.
    """
    settled = answered(200, reply)
    desk.replies += by_call(take=[jobs(job("k1")), ENDING], settle=[settled])

    ended = served(desk)

    result = {"protocol": 1, "key": "k1", "attempt": 1, "result": {"slip_id": "k1o1"}}
    assert calls(desk) == [take(), ("settle", result), take()]
    assert [record.getMessage() for record in caplog.records] == said
    assert (ended.code, ended.reason, ended.details) == ("invalid_input", "malformed", {})
    assert ended.fix == "The malformed fix."
    assert str(ended) == "The malformed title. The malformed fix."


@pytest.mark.parametrize("verdict", ["stop", "unknown"])
def test_an_attempt_that_its_beat_ends_is_cancelled_and_holds_its_slot_until_its_work_ends(
    desk: Desk, verdict: str, caplog: pytest.LogCaptureFixture
) -> None:
    """A beat answered `stop` or `unknown` cancels the work, which settles nothing.

    Scenario: a worker of one slot is handed a job whose work waits, its first beat is answered
    `go_on` and its second `stop`, and then `unknown`; the work takes a tenth of a second to end
    once cancelled.

    Expected behavior:
    - the worker beats for the attempt by its key and number, and settles nothing;
    - the work is cancelled once, and the worker says why;
    - the next `take` is asked only once the work has ended.
    """
    go_on = answered(200, {"verdict": "go_on"})
    ended = answered(200, {"verdict": verdict})
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1")), ENDING], beat=[go_on, ended])

    served(desk, waits)

    assert calls(desk) == [take(1, 60, "shop.wait@1"), BEAT, BEAT, take(1, 60, "shop.wait@1")]
    assert CANCELLED == ["k1"]
    assert [record.getMessage() for record in caplog.records] == [
        f"the work of attempt 1 at `k1` is cancelled: its beat was answered `{verdict}`"
    ]
    assert ASKED_AT[-1] >= ENDED[0]


def test_an_attempt_past_its_deadline_is_cancelled(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """The work of an attempt whose deadline passes is cancelled, and it settles nothing.

    Scenario: a worker is handed a job whose work waits, with a deadline a fifth of a second
    away, and each beat is answered `go_on`.

    Expected behavior:
    - nothing is settled, and the work is cancelled once, for its deadline.
    """
    deadline = instant(0.2)
    go_on = [answered(200, {"verdict": "go_on"})] * 40
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1", deadline)), ENDING], beat=go_on)

    served(desk, waits)

    assert {name for name, _ in calls(desk)} == {"take", "beat"}
    assert CANCELLED == ["k1"]
    assert [record.getMessage() for record in caplog.records] == [
        f"the work of attempt 1 at `k1` is cancelled: its deadline, {deadline}, passed"
    ]


def test_a_worker_of_two_slots_takes_two_jobs_and_does_them_at_once(desk: Desk) -> None:
    """A worker asks for as many jobs as it has free slots, and does their attempts side by side.

    Scenario: a worker of two slots is handed two jobs at once, whose work each ends once two
    have started, and its next `take` is refused for good a little later.

    Expected behavior:
    - its first `take` asks for two jobs;
    - both attempts start before either ends, and each is settled.
    """
    settled = [answered(200, {"verdict": "accepted"})] * 2
    handed = jobs(job("k1", "shop.pair@1"), job("k2", "shop.pair@1"))
    desk.replies += by_call(take=[handed, late(0.3, ENDING)], settle=settled)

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
    - the second `take` asks for no hold, at once;
    - the third holds again, once the refusal's second has passed.
    """
    unavailable = answered(
        503, problem(503, "transient", "unavailable"), PROBLEM, ("Retry-After", "1")
    )
    desk.replies += by_call(take=[unavailable, jobs(), ENDING])

    served(desk)

    assert calls(desk) == [take(), take(1, 0), take()]
    assert ASKED_AT[2] - ASKED_AT[0] >= 1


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
    gaps = [later - earlier for earlier, later in itertools.pairwise(ASKED_AT[:4])]
    assert [gap >= wait for gap, wait in zip(gaps, [0.01, 0.02, 0.02], strict=True)] == [True] * 3
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"`take` is refused as `{reason}`: asking again after 0.01 seconds, and again until "
            "it is answered"
        ),
        "`take` is answered again, after 3 refusals",
    ]


@pytest.mark.parametrize(
    ("status", "code", "reason"),
    [
        pytest.param(404, "not_found", "not_found", id="not_found"),
        pytest.param(403, "refused", "forbidden", id="refused"),
        pytest.param(415, "invalid_input", "unsupported_media_type", id="invalid_input"),
        pytest.param(500, "generic", "internal_error", id="generic"),
    ],
)
def test_a_refusal_that_asking_again_does_not_mend_ends_the_worker(
    desk: Desk, status: int, code: str, reason: str
) -> None:
    """A call refused as `not_found`, `refused`, `invalid_input` or `generic` ends `run()`.

    Scenario: a worker's first `take` is refused with a problem of each of the four classes.

    Expected behavior:
    - `run()` raises `NotServed`, with the problem's class and reason, after one `take`.
    """
    desk.replies.append(answered(status, problem(status, code, reason), PROBLEM))

    ended = served(desk)

    assert (ended.code, ended.reason, len(desk.asked)) == (code, reason, 1)


def test_a_settlement_refused_for_good_ends_the_worker(desk: Desk) -> None:
    """A refusal for good of an attempt's call ends the worker as one of a `take` does.

    Scenario: a worker of two slots is handed a job, whose settlement is refused as `forbidden`,
    while its next `take` is held.

    Expected behavior:
    - the second `take` asks for the one slot that is free;
    - `run()` raises `NotServed` with the settlement's refusal.
    """
    forbidden = answered(403, problem(403, "refused", "forbidden"), PROBLEM)
    held = late(1, jobs())
    desk.replies += by_call(take=[jobs(job("k1")), held], settle=[forbidden])

    ended = served(desk, max_jobs=2)

    assert (ended.code, ended.reason) == ("refused", "forbidden")
    assert [asked for asked in calls(desk) if asked[0] == "take"] == [take(2), take(1)]


def test_a_job_of_a_kind_that_the_worker_does_not_carry_is_said_and_not_settled(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A job of a kind that the worker does not carry is left to end as lost, and said.

    Scenario: a worker that carries `shop.order@1` is handed a job of `shop.other@1`, of
    another kind, and one of `shop.order@2`, of another version.

    Expected behavior:
    - it neither beats for them nor settles them, and takes again;
    - it says each job's key and its kind.
    """
    handed = jobs(job("k1", "shop.other@1"), job("k2", "shop.order@2"))
    desk.replies += by_call(take=[handed, ENDING])

    served(desk)

    assert calls(desk) == [take(), take()]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the job `{key}` is of `{kind}`, which the worker does not carry: it settles "
            "nothing, and its attempt ends as lost"
        )
        for key, kind in (("k1", "shop.other@1"), ("k2", "shop.order@2"))
    ]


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
    accepted = answered(200, {"verdict": "accepted"})
    desk.replies += by_call(take=[jobs(job("k1", "shop.quit@1")), ENDING], settle=[accepted])

    served(desk, quits)

    message = "The kind's code ended cancelled, which the worker did not ask for."
    failure = {"type": "attempt.crashed", "message": message, "retryable": True}
    settled = ("settle", {"protocol": 1, "key": "k1", "attempt": 1, "failure": failure})
    assert calls(desk) == [take(1, 60, "shop.quit@1"), settled, take(1, 60, "shop.quit@1")]
    assert [record.getMessage() for record in caplog.records] == [
        (
            "the work of attempt 1 at `k1` ended cancelled, which the worker did not ask for: "
            "the attempt fails as `attempt.crashed`"
        )
    ]


@pytest.mark.parametrize("stop", [signal.SIGINT, signal.SIGTERM], ids=["SIGINT", "SIGTERM"])
def test_a_signal_stops_the_worker_which_cancels_its_work_and_settles_nothing(
    desk: Desk, stop: signal.Signals, caplog: pytest.LogCaptureFixture
) -> None:
    """`SIGINT` and `SIGTERM` stop a worker: its work is cancelled, and `run()` returns.

    Scenario: a worker's attempt waits, its beats are answered `go_on`, and the program is sent
    the signal once the work has started.

    Expected behavior:
    - `run()` returns once the work has ended;
    - the work is cancelled, the worker says so, and nothing is settled.
    """
    go_on = [answered(200, {"verdict": "go_on"})] * 40
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1"))], beat=go_on)

    def signalled() -> None:
        while not STARTED:
            time.sleep(0.01)
        os.kill(os.getpid(), stop)

    threading.Thread(target=signalled, daemon=True).start()
    Worker([waits], server=desk.address, space="shop").run()

    assert CANCELLED == ["k1"]
    assert "settle" not in {name for name, _ in calls(desk)}
    assert [record.getMessage() for record in caplog.records] == [
        "the work of attempt 1 at `k1` is cancelled: the worker stopped"
    ]
