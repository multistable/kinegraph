# SPDX-License-Identifier: Apache-2.0
"""The clauses of a client of the runs: what it does with each reply of its server.

Each test is one clause, named for its sentence, against the test server. What the server answers
and what must hold stand as plain data at the head of each test, so that the clauses can be read by
another client's tests as they are.
"""

import asyncio
import json
import time
from collections.abc import Callable, Coroutine
from http.server import BaseHTTPRequestHandler
from pathlib import Path
from typing import TypeVar

import pytest
from desk import CREDENTIAL_FILE, PROBLEM, UNAVAILABLE, Desk, Reply, answered, problem, raw
from desk import unjudged as out_of_schema
from pydantic import JsonValue

from kinegraph.runs import (
    CredentialRefused,
    Forbidden,
    InternalError,
    Record,
    Refusal,
    Refused,
    ReplyUnread,
    Runs,
    ServerUnreachable,
    Started,
    StartRefused,
    Unavailable,
)
from kinegraph.server import Server

T = TypeVar("T")

# The id of the run that each clause starts or reads.
RUN = "r1"

# A run's own fields as a server writes them, `running`, which each clause gives the status that it
# reads.
RUNNING: dict[str, JsonValue] = {
    "run": RUN,
    "workflow": "refunds",
    "revision": "sha256:" + "0" * 64,
    "edition": 1,
    "status": "running",
    "written_by": "machine",
    "trigger": "on_start",
    "input": {},
    "started_at": "2026-12-25T09:00:00Z",
    "open": [],
    "changed": 1,
}

# The instant at which a run of the clauses ended.
ENDED_AT = "2026-12-25T09:01:00Z"


def record(number: int, **run: JsonValue) -> dict[str, JsonValue]:
    """Returns a reply to `read` numbered as given, whose run holds the members given over its own.

    The run's own fields are `RUNNING`'s under those given, and are left out where `run` is `None`.
    """
    held: dict[str, JsonValue] = {
        "number": number,
        "firings": [],
        "tokens": [],
        "messages": [],
        "receipts": [],
        "asked_jobs": [],
        "asked_approvals": [],
        "turn_summaries": [],
    }
    if run.get("run", RUN) is not None:
        held["run"] = {**RUNNING, **run}
    return held


def made(desk: Desk) -> Runs:
    """Returns the client of the space `shop` at the test server, with no credential."""
    return Runs(Server.told(desk.address, "shop", {}, "client"))


def ran(act: Callable[[], Coroutine[object, object, T]]) -> T:
    """Returns what an act of the client gives, run to its end."""
    return asyncio.run(act())


def refused(act: Callable[[], Coroutine[object, object, object]]) -> Refusal:
    """Returns the refusal that an act of the client raises, and fails where it raises none."""
    with pytest.raises(Refusal) as raised:
        ran(act)
    return raised.value


def test_a_start_sent_again_under_its_key_answers_duplicate_with_the_first_run(desk: Desk) -> None:
    """A start sent again under its key gives `duplicate` and the first start's run, and no refusal.

    Scenario: a run is started with the key `o1`, and started again with it; the server answers the
    first `started` and the second `duplicate`, each with the run `r1`.

    Expected behavior:
    - the client gives `started` and then `duplicate`, each with `r1`, and raises nothing;
    - both starts sent the same body, which carries the key.
    """
    replies: list[JsonValue] = [
        {"verdict": "started", "run": RUN},
        {"verdict": "duplicate", "run": RUN},
    ]
    sent: JsonValue = {"workflow": "refunds", "key": "o1"}
    desk.replies += [answered(200, reply) for reply in replies]
    runs = made(desk)

    given = [ran(lambda: runs.start("refunds", key="o1")) for _ in replies]

    assert given == [Started.model_validate(reply) for reply in replies]
    assert [asked.body for asked in desk.asked] == [sent, sent]


@pytest.mark.parametrize(
    ("first", "waits"),
    [
        pytest.param(raw(b""), 0.0, id="no-reply"),
        pytest.param(
            answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", "1")), 1.0, id="transient"
        ),
    ],
)
@pytest.mark.usefixtures("quick")
def test_a_start_with_a_key_whose_reply_was_lost_is_sent_again_with_its_first_bytes(
    desk: Desk, first: Reply, waits: float
) -> None:
    """A start with a key is sent again with the same bytes after no reply or a `transient` problem.

    Scenario: a run is started with the key `o1`, labels and an event; the server gives no reply to
    the first try, or refuses it as `unavailable` with `Retry-After: 1`, and answers the second.

    Expected behavior:
    - the client gives the run that the second try answers;
    - the two tries sent the same bytes;
    - the second was sent no sooner than the refusal's wait after the first.
    """
    answer: JsonValue = {"verdict": "started", "run": RUN}
    desk.replies += [first, answered(200, answer)]
    runs = made(desk)

    given = ran(
        lambda: runs.start("refunds", event={"order": "o1"}, key="o1", labels={"team": "billing"})
    )

    assert given == Started.model_validate(answer)
    first_try, second_try = (asked.content for asked in desk.asked)
    assert first_try == second_try
    assert desk.asked[1].at - desk.asked[0].at >= waits


@pytest.mark.parametrize(
    ("reply", "exception"),
    [
        pytest.param(raw(b""), ServerUnreachable, id="no-reply"),
        pytest.param(answered(503, UNAVAILABLE, PROBLEM), Unavailable, id="unavailable"),
    ],
)
@pytest.mark.usefixtures("quick")
def test_a_start_with_no_key_is_never_sent_again(
    desk: Desk, reply: Reply, exception: type[Refusal]
) -> None:
    """A start with no key is sent once, whatever comes back: sent again, it may start a second run.

    Scenario: a run is started with no key, and the server gives no reply, or refuses it as
    `unavailable`.

    Expected behavior:
    - the client raises `ServerUnreachable`, or `Unavailable`, each of the class `transient`;
    - the server was asked once.
    """
    desk.replies.append(reply)
    runs = made(desk)

    refusal = refused(lambda: runs.start("refunds"))

    assert type(refusal) is exception
    assert len(desk.asked) == 1


@pytest.mark.parametrize(
    ("reply", "exception"),
    [
        pytest.param(
            answered(422, problem(422, "refused", "start_refused", step="event"), PROBLEM),
            StartRefused,
            id="start-refused",
        ),
        pytest.param(
            answered(403, problem(403, "refused", "forbidden", permission="start"), PROBLEM),
            Forbidden,
            id="forbidden",
        ),
        pytest.param(
            answered(500, problem(500, "generic", "internal_error"), PROBLEM),
            InternalError,
            id="internal-error",
        ),
    ],
)
@pytest.mark.usefixtures("quick")
def test_a_start_with_a_key_refused_but_as_transient_is_not_sent_again(
    desk: Desk, reply: Reply, exception: type[Refusal]
) -> None:
    """A start with a key that is refused by a class that asking again does not mend is sent once.

    Scenario: a run is started with the key `o1`, and the server refuses it as `start_refused`, as
    `forbidden`, or as `internal_error`.

    Expected behavior:
    - the client raises the exception of the reason;
    - the server was asked once.
    """
    desk.replies.append(reply)
    runs = made(desk)

    refusal = refused(lambda: runs.start("refunds", key="o1"))

    assert type(refusal) is exception
    assert len(desk.asked) == 1


def test_a_problem_is_raised_as_the_exception_of_its_reason_with_the_problem_s_members(
    desk: Desk,
) -> None:
    """A problem raises the exception of its reason, under its class's, with the problem's members.

    Scenario: a record is read, and the server refuses it as `forbidden`, of the class `refused`,
    with the permission that the read needs.

    Expected behavior:
    - the client raises `Forbidden`, which is a `Refused`;
    - it holds the problem's `code`, `reason`, `title`, `details` and `fix`, and says its title.
    """
    given = problem(403, "refused", "forbidden", permission="read")
    desk.replies.append(answered(403, given, PROBLEM))
    runs = made(desk)

    refusal = refused(lambda: runs.read(RUN))

    assert isinstance(refusal, Forbidden)
    assert isinstance(refusal, Refused)
    assert isinstance(given, dict)
    held = (refusal.code, refusal.reason, refusal.title, refusal.details, refusal.fix)
    assert held == tuple(given[name] for name in ("code", "reason", "title", "details", "fix"))
    assert str(refusal) == given["title"]


def test_a_reason_that_the_client_does_not_know_is_raised_as_its_class(desk: Desk) -> None:
    """A reason that the client does not know raises the exception of its class, with its text.

    Scenario: a record is read, and the server refuses it with `paused_space`, a reason that a later
    build adds, of the class `refused`.

    Expected behavior:
    - the client raises `Refused`, the class's own, and no exception of a reason;
    - its `reason` is `paused_space`.
    """
    given = problem(409, "refused", "paused_space")
    desk.replies.append(answered(409, given, PROBLEM))
    runs = made(desk)

    refusal = refused(lambda: runs.read(RUN))

    assert type(refusal) is Refused
    assert refusal.reason == "paused_space"


def turned(path: Path, credential: str, reply: Reply) -> Reply:
    """Returns a reply written once the credential's file holds the credential given."""

    def write(clerk: BaseHTTPRequestHandler) -> None:
        path.write_text(credential)
        reply(clerk)

    return write


@pytest.mark.parametrize("later", [pytest.param("B", id="mended"), pytest.param("A", id="same")])
def test_the_credential_is_read_again_after_a_refusal_of_the_class_unauthenticated(
    desk: Desk, tmp_path: Path, later: str
) -> None:
    """A call refused as `unauthenticated` is sent once more, with the credential read again.

    Scenario: the credential's file holds `A`; a record is read, and the server, as it refuses the
    read as `credential_refused`, has the file hold `B`, or `A` still; then it answers the second
    try, or refuses it so too.

    Expected behavior:
    - the two tries present `A`, and then what the file holds;
    - where the file holds `B`, the record is given; where it holds `A`, `CredentialRefused` is
      raised after the second try, and the read is not sent a third time.
    """
    unauthenticated = answered(
        401, problem(401, "unauthenticated", "credential_refused", check="signature"), PROBLEM
    )
    answers = later != "A"
    second = answered(200, record(1)) if answers else unauthenticated
    source = tmp_path / "credential"
    source.write_text("A")
    desk.replies += [turned(source, later, unauthenticated), second]
    runs = Runs(Server.told(desk.address, "shop", {CREDENTIAL_FILE: str(source)}, "client"))

    if answers:
        assert ran(lambda: runs.read(RUN)) == Record.model_validate(record(1))
    else:
        assert type(refused(lambda: runs.read(RUN))) is CredentialRefused
    presented = [asked.headers["Authorization"] for asked in desk.asked]
    assert presented == ["Bearer A", f"Bearer {later}"]


@pytest.mark.usefixtures("quick")
def test_a_wait_for_the_end_outlives_a_dropped_connection(desk: Desk) -> None:
    """A wait asks a held read again with the same body after no reply, and ends on `ended_at`.

    Scenario: a run is waited on: the server answers the whole record, `running`, numbered 3; gives
    no reply to the held read after 3; answers the same read again with an update whose run is
    `completed`, with its `ended_at`; and answers the last whole read with the record that ended.

    Expected behavior:
    - the client reads the record whole, then after 3, held for 60 seconds, twice, and then whole;
    - the two held reads sent the same bytes;
    - it gives the last whole record.
    """
    ended: dict[str, JsonValue] = {
        "status": "completed",
        "output": {"refund": "f1"},
        "ended_at": ENDED_AT,
    }
    replies = [
        answered(200, record(3)),
        raw(b""),
        answered(200, record(4, **ended)),
        answered(200, record(4, **ended)),
    ]
    whole: JsonValue = {"run": RUN}
    held: JsonValue = {"run": RUN, "after": 3, "wait_seconds": 60}
    desk.replies += replies
    runs = made(desk)

    given = ran(lambda: runs.wait(RUN))

    assert [asked.body for asked in desk.asked] == [whole, held, held, whole]
    assert desk.asked[1].content == desk.asked[2].content
    assert given == Record.model_validate(record(4, **ended))


def test_a_reply_member_that_the_client_does_not_know_is_read_past(desk: Desk) -> None:
    """A member that the client's models do not know is read past, at any depth.

    Scenario: a start's reply holds a member that no build writes, and so does a record, at its
    root, in its run and in what its run waits for.

    Expected behavior:
    - the start gives its verdict and run;
    - the record is read, with what this build knows of it.
    """
    started: JsonValue = {"verdict": "started", "run": RUN, "later": {"deep": [1]}}
    job: JsonValue = {
        "open": "job",
        "node": "n1",
        "tag": "[]",
        "key": "k1",
        "kind": "shop.brief@1",
        "handed_out": False,
        "later": 1,
    }
    read = {**record(2, open=[job], later=True), "later": "x"}
    desk.replies += [out_of_schema(answered(200, started)), out_of_schema(answered(200, read))]
    runs = made(desk)

    given = ran(lambda: runs.start("refunds", key="o1"))
    shown = ran(lambda: runs.read(RUN))

    assert (given.verdict, given.run) == ("started", RUN)
    assert shown.number == read["number"]
    assert shown.run is not None
    assert json.loads(shown.run.model_dump_json())["open"][0]["key"] == "k1"


@pytest.mark.usefixtures("quick")
def test_a_run_of_a_status_that_the_client_does_not_know_has_ended_where_it_holds_ended_at(
    desk: Desk,
) -> None:
    """A run of a status that a later build adds has ended where its record holds `ended_at`.

    Scenario: a run is waited on, whose status is `paused`, a word that a later build adds: the
    whole record holds no `ended_at`, the update after it holds the same status with no
    `ended_at`, the next one holds it with its `ended_at`, and the last whole read holds it too.

    Expected behavior:
    - the wait goes on past the status with no `ended_at`, and ends on the one with it;
    - the client reads whole, after 1, after 2, and whole, and gives the last whole record.
    """
    replies = [
        record(1, status="paused"),
        record(2, status="paused"),
        record(3, status="paused", ended_at=ENDED_AT),
        record(3, status="paused", ended_at=ENDED_AT),
    ]
    afters = [None, 1, 2, None]
    desk.replies += [answered(200, reply) for reply in replies]
    runs = made(desk)

    given = ran(lambda: runs.wait(RUN))

    assert [asked.body.get("after") for asked in desk.asked if isinstance(asked.body, dict)] == (
        afters
    )
    assert given == Record.model_validate(replies[-1])


@pytest.mark.usefixtures("quick")
def test_a_held_read_refused_as_unavailable_waits_as_its_retry_after_says(desk: Desk) -> None:
    """A held read refused as `unavailable` is asked again no sooner than its `Retry-After`.

    Scenario: the client's own waits are made a hundredth of a second; a record is read after 1,
    held for 60 seconds, and the server refuses it as `unavailable` with `Retry-After: 1`, then
    answers it.

    Expected behavior:
    - the record is given;
    - the second try came at least a second after the first, as the header says and the client's
      own wait does not, with the same bytes.
    """
    waits = 1.0
    desk.replies += [
        answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", "1")),
        answered(200, record(2)),
    ]
    runs = made(desk)

    given = ran(lambda: runs.read(RUN, after=1, wait_seconds=60))

    assert given == Record.model_validate(record(2))
    assert desk.asked[1].at - desk.asked[0].at >= waits
    assert desk.asked[0].content == desk.asked[1].content


def test_a_number_past_its_most_is_refused_as_reply_unread(desk: Desk) -> None:
    """A reply whose number is past the most that a published number holds is read as no reply.

    Scenario: a record is read, and the server answers one numbered 2^53, one past the most.

    Expected behavior:
    - the client raises `ReplyUnread`, of the class `generic`;
    - the read was asked once.
    """
    past = 2**53
    desk.replies.append(out_of_schema(answered(200, record(past))))
    runs = made(desk)

    refusal = refused(lambda: runs.read(RUN))

    assert type(refusal) is ReplyUnread
    assert len(desk.asked) == 1


@pytest.mark.usefixtures("quick")
def test_a_read_is_asked_again_only_within_its_asking_seconds(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A read refused again and again is asked only while its asking seconds have not passed.

    Scenario: the asking seconds are made a fifth of a second; a record is read, and the server
    gives no reply to every try, of which it has forty, more than the client makes in twice that.

    Expected behavior:
    - the client raises `ServerUnreachable`;
    - it asked more than once, and the server read no try later than twice the asking seconds
      after the read began, which a try that the client sent before they passed comes within.
    """
    within = 0.2
    monkeypatch.setattr("kinegraph.server.asking.ASKING_SECONDS", within)
    desk.replies += [raw(b"")] * 40
    runs = made(desk)
    began = time.monotonic()

    refusal = refused(lambda: runs.read(RUN))

    assert type(refusal) is ServerUnreachable
    assert len(desk.asked) > 1
    assert all(asked.at - began < 2 * within for asked in desk.asked)
    desk.replies.clear()
