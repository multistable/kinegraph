# SPDX-License-Identifier: Apache-2.0
"""The clauses of a client of the runs that say how long a refused call is asked again.

Each test is one clause, named for its sentence, against the test server, as those of
`test_client.py` are.
"""

import time

import pytest
from clauses import RUN, made, ran, record, refused
from desk import PROBLEM, UNAVAILABLE, Desk, answered, late, problem, raw

from kinegraph import server
from kinegraph.runs import Record, ServerUnreachable, Unavailable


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
    monkeypatch.setattr("kinegraph.server.ASKING_SECONDS", within)
    desk.replies += [raw(b"")] * 40
    runs = made(desk)
    began = time.monotonic()

    refusal = refused(lambda: runs.read(RUN))

    assert type(refusal) is ServerUnreachable
    assert len(desk.asked) > 1
    assert all(asked.at - began < 2 * within for asked in desk.asked)
    desk.replies.clear()


@pytest.mark.usefixtures("quick")
def test_a_held_read_whose_hold_outlasts_its_asking_seconds_is_asked_again(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """The asking seconds count from a call's first refusal, so that a hold takes none of them.

    Scenario: the asking seconds are made a fifth of a second; a record is read after 1, held for
    60 seconds, and the server holds its reply three tenths of a second, longer than the asking
    seconds, then drops the connection, and answers the read asked again.

    Expected behavior:
    - the record is given;
    - the read was asked twice, with the same bytes.
    """
    monkeypatch.setattr(server, "ASKING_SECONDS", 0.2)
    desk.replies += [late(0.3, raw(b"")), answered(200, record(2))]
    runs = made(desk)

    given = ran(lambda: runs.read(RUN, after=1, wait_seconds=60))

    assert given == Record.model_validate(record(2))
    assert [asked.content for asked in desk.asked] == [desk.asked[0].content] * 2


@pytest.mark.usefixtures("quick")
def test_the_asking_seconds_count_from_a_first_refusal_of_the_class_unauthenticated(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A first refusal as `unauthenticated` starts the asking seconds, so the next hold is counted.

    Scenario: the asking seconds are made three tenths of a second; a record is read after 1,
    held for 60 seconds; the server refuses the first try at once as `credential_refused`, holds
    the try with the credential read again 35 hundredths of a second and drops it, and would
    answer a third.

    Expected behavior:
    - the client raises `ServerUnreachable`;
    - the read was asked twice.
    """
    monkeypatch.setattr(server, "ASKING_SECONDS", 0.3)
    unauthenticated = problem(401, "unauthenticated", "credential_refused", check="signature")
    desk.replies += [
        answered(401, unauthenticated, PROBLEM),
        late(0.35, raw(b"")),
        answered(200, record(2)),
    ]
    runs = made(desk)

    refusal = refused(lambda: runs.read(RUN, after=1, wait_seconds=60))

    assert type(refusal) is ServerUnreachable
    assert [asked.content for asked in desk.asked] == [desk.asked[0].content] * 2
    desk.replies.clear()


@pytest.mark.usefixtures("quick")
def test_a_read_whose_first_try_gets_no_reply_in_its_time_is_asked_again(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A read whose first try waits out its reply's time meets its first refusal then, not before.

    Scenario: the asking seconds are made a fifth of a second, and a reply is waited for three
    tenths; a record is read, and the server answers the first try only after six tenths, by
    which time the client has given it up, and answers the try asked again at once.

    Expected behavior:
    - the record is given;
    - the read was asked twice.
    """
    monkeypatch.setattr(server, "ASKING_SECONDS", 0.2)
    monkeypatch.setattr(server, "_REPLY_SECONDS", 0.3)
    replies = [late(0.6, answered(200, record(1))), answered(200, record(1))]
    desk.replies += replies
    runs = made(desk)

    given = ran(lambda: runs.read(RUN))

    assert given == Record.model_validate(record(1))
    assert len(desk.asked) == len(replies)


def test_a_refusal_whose_wait_passes_the_asking_seconds_is_raised_at_once(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A refusal whose wait would start the next try after the asking seconds is raised at once.

    Scenario: the asking seconds are made half a second; a record is read, and the server refuses
    it as `unavailable` with `Retry-After: 1`.

    Expected behavior:
    - the client raises `Unavailable`, in less than the second that the header asks;
    - the read was asked once.
    """
    monkeypatch.setattr(server, "ASKING_SECONDS", 0.5)
    desk.replies.append(answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", "1")))
    runs = made(desk)
    began = time.monotonic()

    refusal = refused(lambda: runs.read(RUN))

    assert type(refusal) is Unavailable
    assert time.monotonic() - began < 1
    assert len(desk.asked) == 1
