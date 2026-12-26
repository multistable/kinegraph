# SPDX-License-Identifier: Apache-2.0
"""How a worker asks a refused call again, and which refusals of a `take` end it.

How it takes jobs, beats for their attempts and settles them is in `test_worker_served.py`, and
what ends an attempt alone in `test_worker_alone.py`. Each worker here ends where the test server
refuses a `take` for good.
"""

import itertools

import pytest
from desk import (
    FIRST_WAIT,
    PROBLEM,
    UNAVAILABLE,
    Desk,
    Reply,
    answered,
    problem,
    raw,
)
from jobs import ENDING, by_call, calls, jobs, served, take
from pydantic import JsonValue
from shop import ORDER

# Each worker here beats and asks a refused call again at the tests' quick pace.
pytestmark = pytest.mark.usefixtures("quick")

# The most that a `take` asked at once may come after the one before it, in seconds.
AT_ONCE = 0.5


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
