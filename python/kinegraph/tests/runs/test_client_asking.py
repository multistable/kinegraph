# SPDX-License-Identifier: Apache-2.0
"""The clauses of a client of the runs that say how long a refused call is asked again.

Each test is one clause, named for its sentence, against the test server, as those of
`test_client.py` are.
"""

import time

import pytest
from clauses import RUN, made, ran, record, refused
from desk import PROBLEM, UNAVAILABLE, Desk, answered, raw

from kinegraph.runs import Record, ServerUnreachable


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
