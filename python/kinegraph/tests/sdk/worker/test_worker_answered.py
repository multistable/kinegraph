# SPDX-License-Identifier: Apache-2.0
"""How a worker reads what the server answers its calls at the edge of their form.

An attempt numbered at the most of its number, and one past it; a job whose deadline names no
instant; a verdict of `settle`, and a kind of value found, that a later build adds; and a reply
whose verdict is known and that is not in that verdict's form, and one whose `verdict` is no
text. How a worker takes jobs, beats for them and settles them is in `test_worker_served.py`;
how it reads a job of another form in `test_worker.py`. Each worker here ends where the test
server refuses a `take` for good, or where it cannot read a reply.
"""

import asyncio

import pytest
from desk import ACCEPTED, GO_ON, Desk, Reply, answered, unjudged
from jobs import ENDING, NAMED, by_call, calls, job, jobs, take
from pydantic import JsonValue
from shop import EXAMPLES, ORDER, Order, Slip

from kinegraph import Job, NotServed, Worker, effect

# The most of an attempt's number.
MOST = 4294967295


@effect("shop.wait@1", examples=EXAMPLES)
async def waits(_job: Job, config: Order) -> Slip:
    """Wait for the desk, which never answers."""
    await asyncio.Event().wait()
    return Slip(slip_id=config.order_id)


# Each worker here beats and asks a refused call again at the tests' quick pace.
pytestmark = pytest.mark.usefixtures("quick")


def settled_with(desk: Desk, reply: Reply) -> NotServed:
    """Returns why a worker of `shop.order@1` ended, whose one job's settlement is answered so."""
    desk.replies += by_call(take=[jobs(job("k1")), ENDING], settle=[reply])
    with pytest.raises(NotServed) as ended:
        Worker([ORDER], server=desk.address, space="shop").run()
    return ended.value


def test_a_job_numbered_at_the_most_is_done_and_one_past_it_ends_the_worker(desk: Desk) -> None:
    """A job numbered at the most of an attempt's number is done, and one past it is not read.

    Scenario: a worker that carries `shop.order@1` is handed the job `k1` at the attempt
    4294967295, whose settlement is answered `accepted`, and the next `take` is refused for good;
    then another worker is handed it at the attempt 4294967296, which the schema of `take`'s reply
    refuses, so the test server serves that reply unjudged.

    Expected behavior:
    - the first settles the attempt at 4294967295 with what the handler gave, and takes again;
    - the second ends with `NotServed`, as a reply that is not read, whose status is 200, and
      settles nothing.
    """
    desk.replies += by_call(take=[jobs({**job("k1"), "attempt": MOST}), ENDING], settle=[ACCEPTED])

    with pytest.raises(NotServed) as ended:
        Worker([ORDER], server=desk.address, space="shop").run()

    assert ended.value.reason == "malformed"
    result = {"protocol": 1, "key": "k1", "attempt": MOST, "result": {"slip_id": "k1o1"}}
    assert calls(desk) == [take(), ("settle", result), take()]

    desk.asked.clear()
    desk.replies += by_call(take=[unjudged(jobs({**job("k1"), "attempt": MOST + 1}))])

    with pytest.raises(NotServed) as ended:
        Worker([ORDER], server=desk.address, space="shop").run()

    assert (ended.value.code, ended.value.reason) == ("generic", "reply_unread")
    assert ended.value.details == {"status": 200}
    assert [name for name, _ in calls(desk)] == ["take"]


def test_a_job_whose_deadline_names_no_instant_ends_the_worker_as_a_reply_not_read(
    desk: Desk,
) -> None:
    """A `take` reply that holds a job whose deadline names no instant is a reply not read.

    Every deadline of a reply is read as the reply is read, before any job of it starts (the laws
    of `kinegraph.sdk.worker`), as the Rust library reads it.

    Scenario: a worker that carries `shop.order@1` is handed two jobs in one reply, the second's
    deadline `2026-13-01T00:00:00Z`, which has an instant's form and names a thirteenth month; a
    settlement would be accepted, and a `take` after it refused for good.

    Expected behavior:
    - the worker ends with `NotServed`, as a reply that is not read, whose status is 200;
    - no job's work runs, and nothing is beaten or settled.
    """
    ran: list[str] = []

    @effect("shop.order@1", examples=EXAMPLES)
    async def recorded(handed: Job, config: Order) -> Slip:
        """Record that the job's work ran, and give a slip of the order."""
        ran.append(handed.key)
        return Slip(slip_id=config.order_id)

    named_none = job("k2", deadline="2026-13-01T00:00:00Z")
    desk.replies += by_call(take=[jobs(job("k1"), named_none), ENDING], settle=[ACCEPTED, ACCEPTED])

    with pytest.raises(NotServed) as ended:
        Worker([recorded], server=desk.address, space="shop").run()

    assert (ended.value.code, ended.value.reason) == ("generic", "reply_unread")
    assert ended.value.details == {"status": 200}
    assert ran == []
    assert [name for name, _ in calls(desk)] == ["take"]


def test_a_settlement_answered_with_a_later_verdict_ends_nothing_more_and_the_worker_goes_on(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A settlement answered with a verdict that is not known does nothing more (worker §3).

    Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered
    `pause`, a verdict that a later build may add, beside a violation; the next `take` is refused
    for good.

    Expected behavior:
    - the worker says nothing of the attempt, takes again, and ends with the refusal of that
      `take`.
    """
    violation: JsonValue = {"at": "/slip_id", "expected": "a text", "found": "number"}

    ended = settled_with(desk, answered(200, {"verdict": "pause", "violation": violation}))

    assert [name for name, _ in calls(desk)] == ["take", "settle", "take"]
    assert [record.getMessage() for record in caplog.records] == []
    assert ended.reason == "malformed"


def test_a_violation_with_a_member_more_and_a_later_found_is_said_with_its_word(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A violation with a member more and a later kind of value found is said with its word.

    Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered
    `violated`, with a violation that holds a member `later` and found `date`; the next `take` is
    refused for good.

    Expected behavior:
    - the worker says that the settlement did not pass, with what was expected and `date` found,
      takes again, and ends with the refusal of that `take`.
    """
    violation: JsonValue = {"at": "/slip_id", "expected": "a text", "found": "date", "later": 1}

    ended = settled_with(desk, answered(200, {"verdict": "violated", "violation": violation}))

    assert [name for name, _ in calls(desk)] == ["take", "settle", "take"]
    said = (
        f"the settlement of the attempt at {NAMED} did not pass, and the attempt failed: a text "
        "expected, and date found"
    )
    assert [record.getMessage() for record in caplog.records] == [said]
    assert ended.reason == "malformed"


@pytest.mark.parametrize(
    "reply",
    [
        pytest.param({"verdict": "violated"}, id="no-violation"),
        pytest.param(
            {
                "verdict": "violated",
                "violation": {"at": "key", "expected": "a text", "found": "number"},
            },
            id="no-pointer",
        ),
    ],
)
def test_a_settlement_answered_violated_with_no_violation_ends_nothing_but_its_attempt(
    desk: Desk, caplog: pytest.LogCaptureFixture, reply: JsonValue
) -> None:
    """A settlement answered `violated` without its violation in form ends its attempt alone.

    It is a reply that is not read, and the verdict is one that this build knows: as a settlement
    refused for good, it does nothing more for the attempt (worker §3).

    Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered
    `violated` with no violation, and then with a violation whose place is `key`, which is no
    pointer; the schema of `settle`'s reply refuses both, so the test server serves them unjudged;
    the next `take` is refused for good.

    Expected behavior:
    - the worker says once that the settlement was refused for good, as a reply not read, whose
      class is `generic`;
    - it takes again, and ends with the refusal of that `take`.
    """
    ended = settled_with(desk, unjudged(answered(200, reply)))

    assert [name for name, _ in calls(desk)] == ["take", "settle", "take"]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the settlement of the attempt at {NAMED} was refused for good, as `reply_unread` of "
            "the class `generic`: nothing more is done for the attempt"
        )
    ]
    assert ended.reason == "malformed"


def test_a_beat_answered_with_no_text_cancels_the_work_and_the_worker_goes_on(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A beat answered with a reply whose `verdict` is no text cancels the work of its attempt.

    It is a reply that is not read, which ends the attempt alone, and the worker goes on; no later
    word is anything but a text.

    Scenario: a worker of one slot is handed a job whose work waits, and its beat is answered with
    a reply whose `verdict` is 1, which the schema of `beat`'s reply refuses, so the test server
    serves it unjudged; the next `take` is refused for good.

    Expected behavior:
    - the work is cancelled, and the worker says that its beat was refused for good, as a reply
      not read, whose class is `generic`;
    - the worker settles nothing, takes again, and ends with the refusal of that `take`.
    """
    no_text = unjudged(answered(200, {"verdict": 1}))
    desk.replies += by_call(take=[jobs(job("k1", "shop.wait@1")), ENDING], beat=[GO_ON, no_text])

    with pytest.raises(NotServed) as ended:
        Worker([waits], server=desk.address, space="shop").run()

    assert ended.value.reason == "malformed"
    assert [name for name, _ in calls(desk)] == ["take", "beat", "beat", "take"]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the work of the attempt at {NAMED} is cancelled: its beat was refused for good, as "
            "`reply_unread` of the class `generic`"
        )
    ]


def test_a_settlement_answered_with_no_text_ends_nothing_more_and_the_worker_goes_on(
    desk: Desk, caplog: pytest.LogCaptureFixture
) -> None:
    """A settlement answered with a reply whose `verdict` is no text ends nothing more.

    It is a reply that is not read: nothing more is done for its attempt, as for a settlement
    refused for good, and the worker goes on; no later word is anything but a text.

    Scenario: a worker that carries `shop.order@1` is handed one job, whose settlement is answered
    with a reply whose `verdict` is 1, which the schema of `settle`'s reply refuses, so the test
    server serves it unjudged; the next `take` is refused for good.

    Expected behavior:
    - the worker says once that the settlement was refused for good, as a reply not read, whose
      class is `generic`;
    - it takes again, and ends with the refusal of that `take`.
    """
    ended = settled_with(desk, unjudged(answered(200, {"verdict": 1})))

    assert [name for name, _ in calls(desk)] == ["take", "settle", "take"]
    assert [record.getMessage() for record in caplog.records] == [
        (
            f"the settlement of the attempt at {NAMED} was refused for good, as `reply_unread` of "
            "the class `generic`: nothing more is done for the attempt"
        )
    ]
    assert ended.reason == "malformed"
