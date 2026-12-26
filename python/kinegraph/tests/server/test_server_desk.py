# SPDX-License-Identifier: Apache-2.0
"""How the test server of `desk.py` judges what it is asked and answers, and when it writes a reply.

These are the twins of the Rust library's `server/desk_judges.rs`. A test whose server found a
fault fails as the server stops; these tests serve it by hand and stop it, and read the fault that
it fails with. Two have no twin, as they hold what only this server does: it judges a reply as it
writes it, so its stop waits for each request to be answered before it reads the faults, for its
longest hold at most, where Rust's server judges a reply's bytes before it holds them, and its
stop joins the thread of each connection. Nor has the test of `by_call`, the aid of `jobs.py` that
gives the server its replies by the call's name, which Rust's server holds itself; it stands here
as it holds what the server says of a call that it has no reply for.
"""

import http.client
import json
import threading
import time
from collections.abc import Callable
from http import HTTPStatus

import pytest
from desk import (
    CALLS,
    GO_ON,
    Desk,
    Reply,
    after,
    answered,
    beat,
    held,
    late,
    problem,
    serving,
)
from jobs import by_call
from pydantic import JsonValue

from kinegraph.formats.runs.calls import BeatReply, BeatVerdict
from kinegraph.server import Answered, Server


def test_the_test_server_fails_its_test_with_a_reply_out_of_the_schema() -> None:
    """A reply that a test scripts out of the schema, not served unjudged, fails the test.

    Scenario: the test server answers a beat with a reply whose `verdict` is no text, and its test
    ends.

    Expected behavior:
    - the test fails as the server stops, naming the call and the pointer of the fault.
    """
    made = serving(None)
    desk = next(made)
    desk.replies.append(answered(200, {"verdict": 1}))

    beat(Server.told(desk.address, "shop", {}))

    with pytest.raises(
        pytest.fail.Exception, match=r"the reply to `beat` does not pass at `/verdict`"
    ):
        next(made, None)


# The longest that a test here waits for the test server to be asked, or to stop: far longer than
# either takes, and less than the server's longest hold.
WITHIN = 2.0

# A beat's body, as the worker asks it.
BEAT_BODY: JsonValue = {"protocol": 1, "key": "k1", "attempt": 1}

# What the test server says before its faults, where it fails a test.
FAILED = "the test server was asked or answered out of its schemas: "


def asked_aside(desk: Desk) -> Callable[[], tuple[int, float]]:
    """Asks the test server a beat on a thread of its own, and returns how to read its answer.

    What it returns waits for the reply, and gives its status and when it was read.
    """
    answers: list[tuple[int, float]] = []

    def ask() -> None:
        status = posted(desk, "beat", BEAT_BODY, WITHIN * 2)
        answers.append((status, time.monotonic()))

    asking = threading.Thread(target=ask)
    asking.start()

    def answer() -> tuple[int, float]:
        asking.join()
        return answers[0]

    return answer


def test_the_test_server_writes_a_reply_held_for_a_call_once_the_call_was_asked_as_often_as_it_waits_for() -> (  # noqa: E501 -- the twin's name
    None
):
    """A reply held for a call is written once the server was asked that call as often as it waits.

    Scenario: the test server's first reply to `beat` is held for a second `beat`; a beat is asked
    on a thread of its own, and once the server holds its reply, a second.

    Expected behavior:
    - the first beat is answered only once the second was asked, and both are answered `200`;
    - the server finds no fault.
    """
    made = serving(None)
    desk = next(made)
    desk.replies += [after("beat", 2, GO_ON), GO_ON]

    first = asked_aside(desk)
    assert desk.awaited_holds(1, WITHIN), "the first beat was not held"
    second = posted(desk, "beat", BEAT_BODY)

    status, answered_at = first()
    asked = desk.asked
    next(made, None)
    assert (status, second) == (HTTPStatus.OK, HTTPStatus.OK)
    assert answered_at >= asked[1].at, "the first beat was answered before the second was asked"


def test_the_test_server_writes_the_replies_that_it_holds_as_it_stops() -> None:
    """Replies held for the stop, or for a call not asked as often, are written as the server stops.

    Scenario: the test server holds its first reply to `beat` for its stop, and its second for
    nine beats; two beats are asked, each on a thread of its own, and the server is stopped once
    it holds both replies.

    Expected behavior:
    - both beats are answered `200`, once the stop began;
    - the stop takes less than half of the longest hold, which a held reply that the stop does not
      wake would wait out;
    - the server finds no fault.
    """
    made = serving(None)
    desk = next(made)
    desk.replies += [held(GO_ON), after("beat", 9, GO_ON)]

    asked = [asked_aside(desk), asked_aside(desk)]
    assert desk.awaited_holds(2, WITHIN), "the two replies were not held"
    began = time.monotonic()
    next(made, None)
    took = time.monotonic() - began

    answers = [answer() for answer in asked]
    assert all(status == HTTPStatus.OK and at >= began for status, at in answers), answers
    assert took < desk.longest_hold / 2, f"the stop took {took} s"


@pytest.mark.parametrize(
    ("reply", "said"),
    [
        pytest.param(
            held(GO_ON),
            "the reply to `beat` was held for the server's stop, which did not come",
            id="for-the-stop",
        ),
        pytest.param(
            after("beat", 9, GO_ON),
            "the reply to `beat` was held for `beat` asked 9 times, and it was asked 1",
            id="for-a-call",
        ),
    ],
)
def test_the_test_server_fails_its_test_with_a_reply_held_past_its_longest_hold(
    reply: Reply, said: str
) -> None:
    """A reply held past the server's longest hold is written, and the server fails its test.

    Scenario: the test server's longest hold is a tenth of a second; it holds its reply to `beat`
    for its stop, or for nine beats, and is asked one beat, which is answered before the server is
    stopped.

    Expected behavior:
    - the beat is answered `200`, no earlier than the longest hold after it was asked;
    - the server fails its test, saying what the reply was held for.
    """
    longest = 0.1
    made = serving(None)
    desk = next(made)
    desk.holding_at_most(longest)
    desk.replies.append(reply)

    status, answered_at = asked_aside(desk)()

    asked = desk.asked[0].at
    assert status == HTTPStatus.OK
    assert answered_at >= asked + longest, f"answered {answered_at - asked} s after it was asked"
    with pytest.raises(pytest.fail.Exception) as failed:
        next(made, None)
    assert str(failed.value) == FAILED + said


def test_the_test_server_judges_a_reply_that_it_held_before_it_reads_its_faults() -> None:
    """A reply held for the stop is judged before the stop reads the server's faults.

    Scenario: the test server holds for its stop a reply to `beat` whose verdict is no text,
    written a fifth of a second after the stop wakes it; a beat is asked on a thread of its own,
    and the server is stopped once it holds the reply.

    Expected behavior:
    - the beat is answered `200`;
    - the stop fails the test with the reply's one fault, at `/verdict`.
    """
    made = serving(None)
    desk = next(made)
    desk.replies.append(held(late(0.2, answered(200, {"verdict": 1}))))

    asked = asked_aside(desk)
    assert desk.awaited_holds(1, WITHIN), "the beat was not held"
    with pytest.raises(pytest.fail.Exception) as failed:
        next(made, None)

    status, _ = asked()
    assert status == HTTPStatus.OK
    assert str(failed.value) == (
        FAILED + "the reply to `beat` does not pass at `/verdict`: "
        "1 is not valid under any of the given schemas"
    )


def test_the_test_server_fails_its_test_with_a_request_still_answered_past_its_longest_hold() -> (
    None
):
    """A stop that gives up its wait for a request still being answered fails the test.

    Scenario: the test server holds for its stop a reply to `beat` written half a second after the
    stop wakes it; a beat is asked on a thread of its own, and once the server holds the reply,
    its longest hold is made a tenth of a second and it is stopped.

    Expected behavior:
    - the stop fails the test with one fault, which says that a request was still being answered;
    - the beat is answered `200` all the same.
    """
    made = serving(None)
    desk = next(made)
    desk.replies.append(held(late(0.5, GO_ON)))

    asked = asked_aside(desk)
    assert desk.awaited_holds(1, WITHIN), "the beat was not held"
    desk.holding_at_most(0.1)
    with pytest.raises(pytest.fail.Exception) as failed:
        next(made, None)

    assert str(failed.value) == FAILED + "a request was still being answered as the server stopped"
    status, _ = asked()
    assert status == HTTPStatus.OK


def test_the_test_server_fails_its_test_with_a_body_out_of_the_schema() -> None:
    """A body that the test server is asked out of its call's schema fails the test.

    Scenario: the test server is asked a beat whose body holds no key, and answers it `go_on`.

    Expected behavior:
    - the call is answered as scripted;
    - the test fails as the server stops, naming the call, the place of the fault and what is
      missing there.
    """
    made = serving(None)
    desk = next(made)
    desk.replies.append(GO_ON)

    answered_status = posted(desk, "beat", {"protocol": 1, "attempt": 1})

    assert answered_status == HTTPStatus.OK
    with pytest.raises(
        pytest.fail.Exception, match=r"the body of `beat` does not pass at the root: 'key'"
    ):
        next(made, None)


@pytest.mark.parametrize(
    "headers",
    [
        pytest.param((), id="no-content-type"),
        pytest.param(
            (("Content-Type", "application/problem+json; charset=utf-8"),), id="with-a-charset"
        ),
    ],
)
def test_the_test_server_judges_a_refusal_as_a_problem_whatever_its_content_type(
    headers: tuple[tuple[str, str], ...],
) -> None:
    """A refusal is judged as a problem by its status, as a worker's client reads it.

    Scenario: the test server refuses a beat as `forbidden` with no permission in its details,
    sent with no `Content-Type` and with one that is not the problem's exactly, and its test ends.

    Expected behavior:
    - the test fails as the server stops, naming the call and the place of the fault.
    """
    made = serving(None)
    desk = next(made)
    whole = problem(403, "refused", "forbidden", permission="work")
    assert isinstance(whole, dict)
    desk.replies.append(answered(403, {**whole, "details": {}}, *headers))

    beat(Server.told(desk.address, "shop", {}))

    with pytest.raises(
        pytest.fail.Exception, match=r"the reply to `beat` does not pass at `/details`"
    ):
        next(made, None)


def test_the_test_server_fails_its_test_when_asked_no_call() -> None:
    """A call that neither the worker's calls' schemas nor a client's name fails the test.

    Scenario: the test server is asked a JSON body at the address of `nothing`, and answers it.

    Expected behavior:
    - the call is answered as scripted;
    - the test fails as the server stops, naming the call that is none.
    """
    made = serving(None)
    desk = next(made)
    desk.replies.append(GO_ON)

    answered_status = posted(desk, "nothing", {"protocol": 1, "key": "k1", "attempt": 1})

    assert answered_status == HTTPStatus.OK
    with pytest.raises(
        pytest.fail.Exception, match=r"`nothing` is no call of the worker's or of a client's"
    ):
        next(made, None)


def test_the_test_server_fails_its_test_when_a_call_is_given_no_reply() -> None:
    """A call that its test gave no reply for is dropped, and fails the test.

    Scenario: the test server is given no reply, and is asked a beat.

    Expected behavior:
    - the connection is closed with nothing written;
    - the test fails as the server stops, saying that the beat was asked and no reply was given.
    """
    made = serving(None)
    desk = next(made)

    with pytest.raises(http.client.RemoteDisconnected):
        posted(desk, "beat", BEAT_BODY)

    with pytest.raises(pytest.fail.Exception) as failed:
        next(made, None)
    assert str(failed.value) == FAILED + "`beat` was asked, and no reply was given"


@pytest.mark.parametrize(
    ("replies", "beats"),
    [
        pytest.param({"take": [GO_ON], "beat": [GO_ON]}, 2, id="a-call-whose-replies-ran-out"),
        pytest.param({"take": [GO_ON]}, 1, id="a-call-given-no-replies"),
    ],
)
def test_the_test_server_fails_its_test_when_by_call_has_no_reply_for_a_call(
    replies: dict[str, list[Reply]], beats: int
) -> None:
    """A call that `by_call` has no reply left for is given none, and fails the test.

    Scenario: the test server answers each call by its name, with a reply to `take` and one to
    `beat`, and is asked two beats; or with a reply to `take` alone, and is asked one beat, a call
    that it was given no reply for.

    Expected behavior:
    - the beats before the last are answered `200`;
    - the last beat's connection is closed with nothing written;
    - the test fails as the server stops, saying that the beat was asked and no reply was given.
    """
    made = serving(None)
    desk = next(made)
    desk.replies += by_call(**replies)

    answered_before = [posted(desk, "beat", BEAT_BODY) for _ in range(beats - 1)]
    with pytest.raises(http.client.RemoteDisconnected):
        posted(desk, "beat", BEAT_BODY)

    with pytest.raises(pytest.fail.Exception) as failed:
        next(made, None)
    assert answered_before == [HTTPStatus.OK] * (beats - 1)
    assert str(failed.value) == FAILED + "`beat` was asked, and no reply was given"


def test_the_test_server_fails_its_test_when_it_cannot_judge(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    """A call whose definitions the schema does not hold fails the test, as nothing is judged.

    Scenario: the test server judges a beat by definitions that `worker.v1.json` does not hold,
    and answers it `go_on`.

    Expected behavior:
    - the call is answered as scripted;
    - the test fails as the server stops, saying that neither the body nor the reply could be
      judged.
    """
    monkeypatch.setitem(CALLS, "beat", ("worker.v1.json", "Missing", "Missing"))
    made = serving(None)
    desk = next(made)
    desk.replies.append(GO_ON)

    answer = beat(Server.told(desk.address, "shop", {}))

    assert answer == Answered(BeatReply(verdict=BeatVerdict.go_on))
    with pytest.raises(
        pytest.fail.Exception,
        match=r"the body of `beat` could not be judged.*the reply to `beat` could not be judged",
    ):
        next(made, None)


def test_a_problem_that_its_schema_refuses_is_refused_as_it_is_built() -> None:
    """A test cannot build a problem that `problem.v1.json` refuses.

    Scenario: a test builds a refusal as `deployment_refused` with none of its details.

    Expected behavior:
    - the building raises at once, naming the reason and the place of the fault.
    """
    with pytest.raises(
        ValueError, match=r"a problem of `deployment_refused` does not pass at `/details`"
    ):
        problem(422, "refused", "deployment_refused")


def posted(desk: Desk, name: str, body: JsonValue, timeout: float = 1) -> int:
    """Returns the status with which the test server answers a body posted at a run call's name.

    It waits for the reply for the time given at most, a second unless a test says.
    """
    asking = http.client.HTTPConnection("127.0.0.1", desk.server_port, timeout=timeout)
    sent = json.dumps(body).encode()
    asking.request("POST", f"/v1/runs/{name}", sent, {"Content-Type": "application/json"})
    status = asking.getresponse().status
    asking.close()
    return status
