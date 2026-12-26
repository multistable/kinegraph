# SPDX-License-Identifier: Apache-2.0
"""What a violation says was expected, which never carries the value that the model refused."""

import asyncio
import json
import re
from collections.abc import Callable
from datetime import UTC, datetime
from typing import Annotated, Literal
from uuid import UUID

import pytest
from pydantic import AfterValidator, BaseModel, ConfigDict, Field, JsonValue
from pydantic_core import PydanticCustomError
from pydantic_core._pydantic_core import list_all_errors
from shop import GIVEN, Reimbursed, Reimbursement, handed, settled

from kinegraph import Example, Job, effect
from kinegraph.sdk.manifested import ERROR_KEYS, OWN_READER, TYPE_KEYS

# A text that looks like a secret, which a violation never carries.
PLANTED = "hunter2-secret"


def _told(value: str) -> str:
    """Refuses a key that does not open with `k-`, by a `ValueError` that says the value."""
    if not value.startswith("k-"):
        msg = f"{value} is no key"
        raise ValueError(msg)
    return value


def _asserted(value: str) -> str:
    """Refuses a key that does not open with `k-`, by an assertion that says the value."""
    assert value.startswith("k-"), f"{value} is no key"
    return value


def _named(value: str) -> str:
    """Refuses a key that does not open with `k-`, by an error type of its own that writes it.

    It puts the value in under a key that pydantic's own messages take from the type, `pattern`.
    """
    if not value.startswith("k-"):
        error_type = "shop.no_key"
        raise PydanticCustomError(error_type, "{pattern} is no key", {"pattern": value})
    return value


def _borrowed(error_type: Literal["value_error", "string_type"]) -> Callable[[str], str]:
    """Returns a validator that refuses a key by an error of its own under one of pydantic's types.

    Its message puts the value in under `expected`, a key that pydantic's own messages take from
    the type.
    """

    def judged(value: str) -> str:
        if not value.startswith("k-"):
            raise PydanticCustomError(error_type, "{expected} is no key", {"expected": value})
        return value

    return judged


class Email(BaseModel):
    """A notice sent by email."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    type: Literal["email"]
    """The way that the notice is sent."""


class Sms(BaseModel):
    """A notice sent by text message."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    type: Literal["sms"]
    """The way that the notice is sent."""


class Keyed(Reimbursement):
    """A reimbursement with keys that the kind's own code judges, and values that pydantic reads."""

    told: Annotated[str, AfterValidator(_told)] = "k-1"
    """A key that a `ValueError` refuses."""
    asserted: Annotated[str, AfterValidator(_asserted)] = "k-1"
    """A key that an assertion refuses."""
    named: Annotated[str, AfterValidator(_named)] = "k-1"
    """A key that an error type of the kind's own refuses."""
    as_value_error: Annotated[str, AfterValidator(_borrowed("value_error"))] = "k-1"
    """A key that an error of the kind's own refuses, under pydantic's type `value_error`."""
    as_string_type: Annotated[str, AfterValidator(_borrowed("string_type"))] = "k-1"
    """A key that an error of the kind's own refuses, under pydantic's type `string_type`."""
    token: UUID | None = None
    """The payment desk's token for the reimbursement."""
    notice: Annotated[Email | Sms, Field(discriminator="type")] | None = None
    """How the buyer is told."""
    lines: list[int] = Field(default_factory=list[int], max_length=2)
    """The cents of each line to reimburse, two at most."""


# Whether the handler ran.
RAN: list[Keyed] = []


# What the example reimbursement gives.
REIMBURSED = Reimbursed(reimbursement_id="r1", paidAt=datetime(2026, 12, 1, 9, 30, tzinfo=UTC))


@effect(
    "shop.reimburse@1",
    examples=[Example(Keyed.model_validate_json(json.dumps(GIVEN)), REIMBURSED)],
)
async def keyed(job: Job, config: Keyed) -> Reimbursed:
    """Reimburse an order at the shop's payment desk, against its keys."""
    RAN.append(config)
    return Reimbursed(reimbursement_id=job.key, paidAt=config.paid_at)


@pytest.fixture(autouse=True)
def fresh() -> None:
    """Clears what the handler ran with."""
    RAN.clear()


def violated(config: dict[str, JsonValue]) -> JsonValue:
    """Returns the details of the failure that an attempt with a configuration settles with."""
    body = settled(asyncio.run(keyed.attempt(handed(config))))
    failure = body["failure"]
    assert isinstance(failure, dict)
    assert failure["type"] == "given.violated"
    assert not RAN
    return failure["details"]


@pytest.mark.parametrize(
    ("config", "at", "found"),
    [
        pytest.param({"told": PLANTED}, "/told", "string", id="a-value-error"),
        pytest.param({"asserted": PLANTED}, "/asserted", "string", id="an-assertion"),
        pytest.param({"named": PLANTED}, "/named", "string", id="an-error-type-of-the-kinds-own"),
        pytest.param(
            {"as_value_error": PLANTED}, "/as_value_error", "string", id="a-borrowed-value-error"
        ),
        pytest.param(
            {"as_string_type": PLANTED}, "/as_string_type", "string", id="a-borrowed-string-type"
        ),
        pytest.param({"token": PLANTED}, "/token", "string", id="a-parser-that-says-the-input"),
        pytest.param({"notice": {"type": PLANTED}}, "/notice", "object", id="a-unions-tag"),
    ],
)
def test_a_value_that_a_message_would_say_is_said_in_the_librarys_words(
    config: dict[str, JsonValue], at: str, found: str
) -> None:
    """A failure whose message puts in text of the input or of the kind's code keeps none of it.

    Scenario: a kind is handed a text that looks like a secret where its own validator refuses it
    by a `ValueError`, by an assertion, by an error type of its own and by errors of its own under
    pydantic's types `value_error` and `string_type`, each of which writes the text, where
    pydantic's UUID parser refuses it, and as a tagged union's tag.

    Expected behavior:
    - the attempt fails with `given.violated`, at the value's place under `/config`, expecting a
      value that the type's own reader takes, the Rust library's words;
    - no part of the violation holds the text.
    """
    violation = violated({**GIVEN, **config})

    assert violation == {"at": "/config" + at, "expected": OWN_READER, "found": found}
    assert PLANTED not in json.dumps(violation)


def test_a_message_of_pydantics_own_is_kept_as_it_words_json() -> None:
    """A failure of pydantic's own is said in the words that pydantic gives a JSON input.

    Scenario: a kind that takes a list of lines is handed an object there, which pydantic words
    as an array, where its words for a Python input name a list.

    Expected behavior:
    - the attempt fails with `given.violated` at the lines, under `/config`, expecting a valid
      array, in pydantic's words for JSON.
    """
    violation = violated({**GIVEN, "lines": {}})

    assert violation == {
        "at": "/config/lines",
        "expected": "Input should be a valid array",
        "found": "object",
    }


def test_a_bound_of_a_length_is_said_without_the_length_found() -> None:
    """A list longer than its type takes is said to be held to its bound, and not how long it is.

    Scenario: a kind takes two lines at most, and is handed seven.

    Expected behavior:
    - the attempt fails with `given.violated` at the lines, under `/config`, expecting a list of 2
      items at most, in pydantic's words, which say no length of the input.
    """
    violation = violated({**GIVEN, "lines": [1, 2, 3, 4, 5, 6, 7]})

    assert violation == {
        "at": "/config/lines",
        "expected": "List should have at most 2 items after validation",
        "found": "array",
    }


def test_each_key_that_pydantics_messages_put_in_is_classed() -> None:
    """Each key of the installed pydantic-core's messages is classed as the type's or refused.

    Scenario: the templates of every error type that pydantic-core states are read, and the keys
    that each puts in are gathered.

    Expected behavior:
    - each key is one of the keys that the type gives, or one of those refused, and no key is in
      both, so a key that a later pydantic-core brings fails here until it is classed.
    """
    templates = [error["message_template_python"] for error in list_all_errors()]
    keys = {key for template in templates for key in re.findall(r"\{(\w+)\}", template)}

    assert keys <= TYPE_KEYS | ERROR_KEYS
    assert not TYPE_KEYS & ERROR_KEYS
