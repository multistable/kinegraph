# SPDX-License-Identifier: Apache-2.0
"""The clauses of a client of the runs that say what becomes of a message that it sends.

Each test is one clause, named for its sentence, against the test server, as those of
`test_runs.py` are.
"""

import inspect
from collections.abc import Callable, Coroutine

import pytest
from clauses import RUN, made, ran, refused
from desk import PROBLEM, UNAVAILABLE, Desk, Reply, answered, problem, raw, unjudged
from pydantic import JsonValue, ValidationError

from kinegraph.client import (
    Forbidden,
    InternalError,
    MessageReply,
    MessageReplyAdmitted,
    MessageReplyDuplicate,
    MessageReplyFull,
    MessageReplyLater,
    MessageReplyNoReceive,
    MessageReplyRunEnded,
    MessageReplyTaken,
    MessageReplyViolated,
    NotFound,
    Refusal,
    ReplyUnread,
    Runs,
)

# The act of sending a message of the clauses: `p1`, for the receive `paid`, of an order.
Sending = Callable[[], Coroutine[object, object, MessageReply]]


def sending(runs: Runs) -> Sending:
    """Returns the act of sending the run a message `p1`, for the receive `paid`, of an order."""
    return lambda: runs.message(RUN, "paid", {"order": "o1"}, message_id="p1")


@pytest.mark.parametrize("payload", [{"order": "o1"}, None])
def test_a_message_is_sent_with_its_caller_s_id_and_its_answer_is_given(
    desk: Desk, payload: JsonValue
) -> None:
    """A message is sent once, with the id and the payload that its caller gives, null among them.

    Scenario: a run is sent a message `p1` for the receive `paid`, of an order, and then one whose
    payload is `None`; the server answers `admitted`.

    Expected behavior:
    - the client gives `MessageReplyAdmitted`;
    - the server was asked `message` once, with the run, the id, the receive and the payload.
    """
    desk.replies.append(answered(200, {"verdict": "admitted"}))
    runs = made(desk)

    given = ran(lambda: runs.message(RUN, "paid", payload, message_id="p1"))

    assert type(given) is MessageReplyAdmitted
    assert [(asked.path, asked.body) for asked in desk.asked] == [
        (
            "/v1/spaces/shop/runs/message",
            {"run": RUN, "id": "p1", "receive": "paid", "payload": payload},
        )
    ]


def test_a_message_s_id_is_its_caller_s_to_give_and_has_no_default() -> None:
    """A message cannot be sent with no id, since the client makes none.

    Scenario: the parameters that `Runs.message` takes are read.

    Expected behavior:
    - `message_id` is given by its name alone, and has no default.
    """
    message_id = inspect.signature(Runs.message).parameters["message_id"]

    assert message_id.kind is inspect.Parameter.KEYWORD_ONLY
    assert message_id.default is inspect.Parameter.empty


@pytest.mark.parametrize(
    ("verdict", "case"),
    [
        ("run_ended", MessageReplyRunEnded),
        ("no_receive", MessageReplyNoReceive),
        ("duplicate", MessageReplyDuplicate),
        ("taken", MessageReplyTaken),
        ("full", MessageReplyFull),
        ("admitted", MessageReplyAdmitted),
        ("kept", MessageReplyLater),
    ],
)
def test_each_verdict_is_given_as_its_class_and_none_raises(
    desk: Desk, verdict: str, case: type[MessageReply]
) -> None:
    """What the run made of a message is given as the verdict's class, and is no refusal.

    Scenario: a run is sent a message, and the server answers each verdict that holds nothing
    beside it, and `kept`, a word that a later build adds, each with a member that no build writes.

    Expected behavior:
    - the client gives the class that bears the verdict, and `MessageReplyLater` for `kept`, with
      the verdict as its word, and raises nothing;
    - the message was sent once.
    """
    desk.replies.append(answered(200, {"verdict": verdict, "later": 1}))
    runs = made(desk)

    given = ran(sending(runs))

    assert type(given) is case
    assert given.verdict == verdict
    assert len(desk.asked) == 1


def test_a_message_whose_payload_does_not_pass_is_given_with_its_violation(desk: Desk) -> None:
    """A message that is `violated` is given with the place, what was expected and what was found.

    Scenario: a run is sent a message, and the server answers `violated`, as the payload holds no
    `cents`.

    Expected behavior:
    - the client gives `MessageReplyViolated`, and raises nothing;
    - its violation holds the three members that the server wrote.
    """
    violation: JsonValue = {"at": "/cents", "expected": "an integer", "found": "missing"}
    desk.replies.append(answered(200, {"verdict": "violated", "violation": violation}))
    runs = made(desk)

    given = ran(sending(runs))

    assert isinstance(given, MessageReplyViolated)
    assert given.violation.model_dump(mode="json") == violation


def test_a_violated_with_no_violation_is_refused_as_reply_unread(desk: Desk) -> None:
    """An answer whose verdict this build knows, and which is not in its form, is no later answer.

    Scenario: a run is sent a message, and the server answers `violated` with no violation.

    Expected behavior:
    - the client raises `ReplyUnread`, and gives no `MessageReplyLater`;
    - the message was sent once.
    """
    desk.replies.append(unjudged(answered(200, {"verdict": "violated"})))
    runs = made(desk)

    refusal = refused(sending(runs))

    assert type(refusal) is ReplyUnread
    assert len(desk.asked) == 1


@pytest.mark.parametrize(
    "answer",
    [
        pytest.param({"verdict": ["admitted"]}, id="verdict-a-list"),
        pytest.param({}, id="no-verdict"),
        pytest.param(["admitted"], id="no-object"),
    ],
)
def test_an_answer_that_names_no_verdict_is_refused_as_reply_unread(
    desk: Desk, answer: JsonValue
) -> None:
    """An answer whose verdict is no text, or that holds none, is no answer of any build.

    Scenario: a run is sent a message, and the server answers an object whose verdict is a list, an
    object with no verdict, and a list.

    Expected behavior:
    - the client raises `ReplyUnread`;
    - the message was sent once.
    """
    desk.replies.append(unjudged(answered(200, answer)))
    runs = made(desk)

    refusal = refused(sending(runs))

    assert type(refusal) is ReplyUnread
    assert len(desk.asked) == 1


@pytest.mark.parametrize(
    "first",
    [
        pytest.param(raw(b""), id="no-reply"),
        pytest.param(answered(503, UNAVAILABLE, PROBLEM), id="unavailable"),
    ],
)
@pytest.mark.usefixtures("quick")
def test_a_message_whose_reply_was_lost_is_sent_again_with_its_first_bytes(
    desk: Desk, first: Reply
) -> None:
    """A message is sent again with its id after no reply or a `transient` problem.

    Scenario: a run is sent a message; the server gives no reply to the first try, or refuses it
    as `unavailable`, and answers the second `duplicate`, as the run took the first.

    Expected behavior:
    - the client gives `MessageReplyDuplicate`, and raises nothing;
    - the two tries sent the same bytes, the id among them.
    """
    desk.replies += [first, answered(200, {"verdict": "duplicate"})]
    runs = made(desk)

    given = ran(sending(runs))

    assert type(given) is MessageReplyDuplicate
    first_try, second_try = (asked.content for asked in desk.asked)
    assert first_try == second_try


@pytest.mark.parametrize(
    ("reply", "exception"),
    [
        pytest.param(
            answered(404, problem(404, "not_found", "not_found"), PROBLEM), NotFound, id="not-found"
        ),
        pytest.param(
            answered(403, problem(403, "refused", "forbidden", permission="message"), PROBLEM),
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
def test_a_message_refused_but_as_transient_is_not_sent_again(
    desk: Desk, reply: Reply, exception: type[Refusal]
) -> None:
    """A message that is refused by a class that asking again does not mend is sent once.

    Scenario: a run is sent a message, and the server refuses it as `not_found`, as `forbidden`, or
    as `internal_error`.

    Expected behavior:
    - the client raises the exception of the reason;
    - the server was asked once.
    """
    desk.replies.append(reply)
    runs = made(desk)

    refusal = refused(sending(runs))

    assert type(refusal) is exception
    assert len(desk.asked) == 1


@pytest.mark.parametrize(
    ("receive", "message_id"),
    [
        pytest.param("paid", "", id="id-empty"),
        pytest.param("paid", "p" * 129, id="id-past-its-most"),
        pytest.param("the payment", "p1", id="receive-not-a-name"),
    ],
)
def test_an_argument_that_the_message_s_model_refuses_is_raised_before_anything_is_sent(
    desk: Desk, receive: str, message_id: str
) -> None:
    """An argument that a message's body does not take raises pydantic's error, and sends nothing.

    Scenario: a run is sent a message with an empty id, one with an id of 129 characters, one past
    the most, and one for a receive named `the payment`, which is not a name.

    Expected behavior:
    - the client raises pydantic's `ValidationError`, which is no `Refusal`;
    - the server was asked nothing.
    """
    runs = made(desk)

    with pytest.raises(ValidationError) as raised:
        ran(lambda: runs.message(RUN, receive, {"order": "o1"}, message_id=message_id))

    assert not isinstance(raised.value, Refusal)
    assert desk.asked == []
