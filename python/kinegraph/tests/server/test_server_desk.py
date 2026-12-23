# SPDX-License-Identifier: Apache-2.0
"""How the test server of `desk.py` judges what it is asked and what it answers.

These are the twins of the Rust library's `server/desk_judges.rs`. A test whose server found a
fault fails as the server stops; these tests serve it by hand and stop it, and read the fault that
it fails with.
"""

import http.client
import json
from http import HTTPStatus

import pytest
from desk import (
    CALLS,
    GO_ON,
    Desk,
    answered,
    beat,
    problem,
    serving,
)
from pydantic import JsonValue

from kinegraph.runs.calls import BeatReply, BeatVerdict
from kinegraph.server import Answered, Server


def test_the_test_server_fails_its_test_with_a_reply_out_of_the_schema() -> None:
    """A reply that a test scripts out of the schema, not served unjudged, fails the test.

    Scenario: the test server answers a beat with a verdict that is none, and its test ends.

    Expected behavior:
    - the test fails as the server stops, naming the call and the pointer of the fault.
    """
    made = serving(None)
    desk = next(made)
    desk.replies.append(answered(200, {"verdict": "maybe"}))

    beat(Server.told(desk.address, "shop", {}))

    with pytest.raises(
        pytest.fail.Exception, match=r"the reply to `beat` does not pass at `/verdict`"
    ):
        next(made, None)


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
    """A call that the worker calls' schema does not name fails the test.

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
    with pytest.raises(pytest.fail.Exception, match=r"`nothing` is no call of `worker\.v1\.json`"):
        next(made, None)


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
    monkeypatch.setitem(CALLS, "beat", ("Missing", "Missing"))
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


def posted(desk: Desk, name: str, body: JsonValue) -> int:
    """Returns the status with which the test server answers a body posted at a run call's name."""
    asking = http.client.HTTPConnection("127.0.0.1", desk.server_port, timeout=1)
    sent = json.dumps(body).encode()
    asking.request("POST", f"/v1/runs/{name}", sent, {"Content-Type": "application/json"})
    status = asking.getresponse().status
    asking.close()
    return status
