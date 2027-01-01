# SPDX-License-Identifier: Apache-2.0
"""The models of a client's call `message`: what they write and read, and that they are current."""

import json
from pathlib import Path

import pytest
from generated import Checked, checked
from pydantic import JsonValue

from kinegraph.formats.model import Model
from kinegraph.formats.runs import message
from kinegraph.formats.runs.message import (
    MessageBody,
    MessageCall,
    MessageReplyAdmitted,
    MessageReplyDuplicate,
    MessageReplyFull,
    MessageReplyLater,
    MessageReplyNoReceive,
    MessageReplyRunEnded,
    MessageReplyTaken,
    MessageReplyViolated,
)

# The model that the generator writes.
MODEL = Path(message.__file__)


@pytest.mark.parametrize(
    "payload",
    [
        pytest.param({"order": "o1", "note": None}, id="object"),
        pytest.param(["o1", 2], id="list"),
        pytest.param("o1", id="text"),
        pytest.param(5, id="number"),
        pytest.param(None, id="null"),
    ],
)
def test_a_message_writes_each_member_and_its_payload_of_any_form_null_too(
    payload: JsonValue,
) -> None:
    """A message's body holds its four members, and its payload as given, where that is null too.

    Scenario: a message `p1` to the run `r1`, for the receive `paid`, is written with a payload of
    each form of JSON: an object that holds a null, a list, a text, a number, and null.

    Expected behavior:
    - each holds the run, the id, the receive and the payload, as given, and nothing else.
    """
    body = MessageBody(run="r1", id="p1", receive="paid", payload=payload)

    assert json.loads(body.written()) == {
        "run": "r1",
        "id": "p1",
        "receive": "paid",
        "payload": payload,
    }


@pytest.mark.parametrize(
    ("verdict", "case"),
    [
        ("run_ended", MessageReplyRunEnded),
        ("no_receive", MessageReplyNoReceive),
        ("violated", MessageReplyViolated),
        ("duplicate", MessageReplyDuplicate),
        ("taken", MessageReplyTaken),
        ("full", MessageReplyFull),
        ("admitted", MessageReplyAdmitted),
        ("kept", MessageReplyLater),
    ],
)
def test_an_answer_reads_as_the_class_of_its_verdict_and_a_later_word_as_the_later_one(
    verdict: str, case: type[Model]
) -> None:
    """Each verdict's answer is read as its own class, and one that a later build adds as `Later`.

    Scenario: an answer to `message` says each of the seven verdicts in turn, `violated` with its
    violation, and then `kept`, a word that a later build adds.

    Expected behavior:
    - each is read as the class that bears its verdict, and `kept` as `MessageReplyLater`;
    - each holds what the answer says, whole.
    """
    answer: dict[str, JsonValue] = {"verdict": verdict}
    if case is MessageReplyViolated:
        answer["violation"] = {"at": "/order", "expected": "a text", "found": "missing"}

    read = MessageCall.model_validate_json(json.dumps(answer)).root

    assert type(read) is case
    assert json.loads(read.written()) == answer


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    payload: JsonValue\n", "", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed model with the profile `message`, first
    as it is, then with a field taken out.

    Expected behavior:
    - the copy as it is passes;
    - the other fails, and the check leaves it as it was.
    """
    assert checked(tmp_path, MODEL, "message", there, planted) == Checked(exits=exits, left=True)
