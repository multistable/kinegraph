# SPDX-License-Identifier: Apache-2.0
"""The place where a configuration that its model refuses is at, as an attempt's failure says it."""

import asyncio
import json
from datetime import datetime
from decimal import Decimal
from typing import Annotated, Literal

import pytest
from pydantic import BaseModel, BeforeValidator, ConfigDict, Field, JsonValue
from shop import Receipt, handed, same, settled

from kinegraph import Example, Job, Takes, effect


class Email(BaseModel):
    """A notice sent by email."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    type: Literal["email"]
    """The way that the notice is sent."""
    email: str
    """The address."""
    sent_at: datetime
    """When it was sent."""


class Sms(BaseModel):
    """A notice sent by text message."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    type: Literal["sms"]
    """The way that the notice is sent."""
    phone: str
    """The number."""


def _in_cents(value: object) -> object:
    """Reads an amount given as text in units as cents, which a whole number does not take."""
    return Decimal(value) * 100 if isinstance(value, str) else value


def _limit(value: object) -> object:
    """Reads a limit of 0 as none, and one given as text as a decimal, neither a whole number."""
    if value == 0:
        return None
    return Decimal(value) if isinstance(value, str) else value


class Line(BaseModel):
    """A line of the order."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    limit: Annotated[int, BeforeValidator(_limit)]
    """The most that the line refunds, in cents."""


class Gift(BaseModel):
    """A gift of the order."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    wrapped: bool
    """Whether it is wrapped."""


class Parcel(BaseModel):
    """A parcel of a box."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    grams: int
    """Its weight."""


class Box(BaseModel):
    """A box of the order."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    parcel: Parcel
    """The parcel in it."""


class Refund(BaseModel):
    """What a refund takes, which takes no value of another type than its field's."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    order_id: Annotated[str, Takes.expression]
    """The order to refund."""
    at: Annotated[datetime, Takes.expression]
    """When the order was paid."""
    lines: Annotated[list[int], Takes.expression] = Field(default_factory=list[int])
    """The cents of each line to refund."""
    limits: Annotated[dict[str, int], Takes.expression] = Field(default_factory=dict[str, int])
    """The most that each desk refunds, in cents."""
    either: Annotated[int | str, Takes.expression] = 0
    """A number or a text."""
    when: Annotated[list[datetime] | int, Takes.expression] = 0
    """The instants of the refund's lines, or how many there are."""
    notice: Annotated[Email | Sms, Field(discriminator="type")] | None = None
    """How the buyer is told."""
    pair: tuple[int, int] = (0, 0)
    """The first and the last line."""
    boxes: list[list[int]] = Field(default_factory=list[list[int]])
    """The grams of each parcel of each box."""
    cents: Annotated[int, BeforeValidator(_in_cents)] = 0
    """The amount, which may be given as text in units."""
    line: Line | None = None
    """The line to refund."""
    limit: int | None = None
    """The most that the refund refunds, in cents, or none."""
    gift: Gift | None = None
    """The gift that came with the order."""
    wrapped: bool = False
    """Whether the refund is wrapped as a gift."""
    box: Box | None = None
    """The box to send back."""
    parcel: dict[str, int] = Field(default_factory=dict[str, int])
    """The grams of each parcel sent back alone, by its name."""
    by_line: dict[int, str] = Field(default_factory=dict[int, str])
    """A note for each line, by its number."""


GIVEN: dict[str, JsonValue] = {"order_id": "o1", "at": "2026-12-01T09:30:00Z"}

# Whether the handler ran.
RAN: list[Refund] = []


@effect(
    "shop.refund@1",
    examples=[Example(Refund.model_validate_json(json.dumps(GIVEN)), Receipt(refund_id="r1"))],
)
async def refund(job: Job, config: Refund) -> Receipt:
    """Refund an order at the shop's payment desk."""
    RAN.append(config)
    return Receipt(refund_id=job.key)


@pytest.fixture(autouse=True)
def fresh() -> None:
    """Clears what the handler ran with."""
    RAN.clear()


@pytest.mark.parametrize(
    ("config", "violation"),
    [
        pytest.param(
            {"at": "2026-12-01T09:30:00Z"},
            {"at": "/order_id", "expected": "Field required", "found": "missing"},
            id="missing",
        ),
        pytest.param(
            {**GIVEN, "order_id": 7},
            {"at": "/order_id", "expected": "Input should be a valid string", "found": "number"},
            id="of-another-kind",
        ),
        pytest.param(
            {**GIVEN, "at": "today"},
            {
                "at": "/at",
                "expected": "Input should be a valid datetime, input is too short",
                "found": "string",
            },
            id="not-an-instant",
        ),
        pytest.param(
            {**GIVEN, "order_id": False},
            {"at": "/order_id", "expected": "Input should be a valid string", "found": "boolean"},
            id="a-boolean",
        ),
        pytest.param(
            {**GIVEN, "note": None},
            {"at": "/note", "expected": "Extra inputs are not permitted", "found": "null"},
            id="unknown-key",
        ),
        pytest.param(
            {**GIVEN, "lines": [500, 2.5]},
            {"at": "/lines/1", "expected": "Input should be a valid integer", "found": "number"},
            id="in-a-list",
        ),
        pytest.param(
            {**GIVEN, "boxes": [[500, 600, 2.5]]},
            {"at": "/boxes/0/2", "expected": "Input should be a valid integer", "found": "number"},
            id="in-a-list-of-lists",
        ),
        pytest.param(
            {**GIVEN, "pair": [1]},
            {"at": "/pair/1", "expected": "Field required", "found": "missing"},
            id="a-missing-item-of-a-list",
        ),
        pytest.param(
            {**GIVEN, "limits": {"desk/a~b": [1]}},
            {
                "at": "/limits/desk~1a~0b",
                "expected": "Input should be a valid integer",
                "found": "array",
            },
            id="a-key-that-a-pointer-escapes",
        ),
        pytest.param(
            {**GIVEN, "either": {}},
            {"at": "/either", "expected": "Input should be a valid integer", "found": "object"},
            id="in-a-union",
        ),
        pytest.param(
            {**GIVEN, "when": ["2026-12-01T09:30:00Z", "today"]},
            {
                "at": "/when/1",
                "expected": "Input should be a valid datetime, input is too short",
                "found": "string",
            },
            id="in-a-union-over-a-list",
        ),
        pytest.param(
            {**GIVEN, "notice": {"type": "email", "email": "a@example.com", "sent_at": "today"}},
            {
                "at": "/notice/sent_at",
                "expected": "Input should be a valid datetime, input is too short",
                "found": "string",
            },
            id="in-a-tagged-union-whose-tag-names-a-key",
        ),
        pytest.param(
            {**GIVEN, "notice": {"type": "email", "email": "a@example.com"}},
            {"at": "/notice/sent_at", "expected": "Field required", "found": "missing"},
            id="missing-in-a-tagged-union-whose-tag-names-a-key",
        ),
        pytest.param(
            {**GIVEN, "notice": {"type": "email", "email": "today", "sent_at": "today"}},
            {
                "at": "/notice",
                "expected": "Input should be a valid datetime, input is too short",
                "found": "object",
            },
            id="where-two-places-hold-equal-values",
        ),
        pytest.param(
            {**GIVEN, "cents": "1.5"},
            {"at": "", "expected": "Input should be a valid integer", "found": "object"},
            id="of-a-value-that-the-model-made",
        ),
        pytest.param(
            {**GIVEN, "line": {"limit": "5"}, "limit": None},
            {"at": "", "expected": "Input should be a valid integer", "found": "object"},
            id="of-a-value-that-the-model-made-beside-a-null",
        ),
        pytest.param(
            {**GIVEN, "line": {"limit": 0}, "limit": None},
            {"at": "/limit", "expected": "Input should be a valid integer", "found": "null"},
            id="of-a-value-that-the-model-made-equal-to-another-place",
        ),
        pytest.param(
            {**GIVEN, "gift": {"wrapped": 1}, "wrapped": True},
            {
                "at": "/gift/wrapped",
                "expected": "Input should be a valid boolean",
                "found": "number",
            },
            id="beside-a-value-that-python-takes-as-equal",
        ),
        pytest.param(
            {**GIVEN, "box": {"parcel": {}}, "parcel": {}},
            {"at": "", "expected": "Field required", "found": "object"},
            id="missing-where-two-places-hold-equal-values",
        ),
        pytest.param(
            {**GIVEN, "by_line": {"x": "a"}},
            {
                "at": "",
                "expected": "Input should be a valid integer, unable to parse string as an integer",
                "found": "object",
            },
            id="a-key-that-the-model-refuses",
        ),
        pytest.param(
            {**GIVEN, "by_line": {"order_id": "a"}, "order_id": "order_id"},
            {
                "at": "/order_id",
                "expected": "Input should be a valid integer, unable to parse string as an integer",
                "found": "string",
            },
            id="a-key-that-the-model-refuses-whose-text-another-place-holds",
        ),
    ],
)
def test_a_configuration_that_its_model_refuses_fails_the_attempt_with_its_violation(
    config: dict[str, JsonValue], violation: dict[str, str]
) -> None:
    """A configuration that its model refuses fails the attempt, and no handler runs.

    Scenario: the attempt is handed a configuration that the model refuses at one place, which
    some readings of pydantic's place pass beside: a union's member that pydantic names, an
    index read against the list around it, a tag that names a key, a place that holds a value
    that Python takes as equal and JSON writes apart, a place that holds the text of a key that
    the model refuses.

    Expected behavior:
    - the attempt fails with `config.violated`, which another attempt cannot mend;
    - its details are the violation: the place, as a JSON Pointer into the configuration as it
      arrived, where the value refused is the fault's own and no other place holds one equal to
      it, and else one above the fault, or, where the value refused is not the fault's own, such
      as a value that the model made or the text of a key that it refuses, the place beside it
      that holds an equal value; pydantic's words for what it expected; and the kind of what the
      place holds;
    - its message names the kind, what was expected and the place;
    - the body holds the job's key and the attempt's number, and passes its definition;
    - the handler does not run.
    """
    body = settled(asyncio.run(refund.attempt(handed(config))))

    failure = body["failure"]
    assert isinstance(failure, dict)
    message = failure.pop("message")
    failed = {"type": "config.violated", "details": violation, "retryable": False}
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "failure": failed})
    assert message == (
        "The configuration is refused by the model of `shop.refund@1`: "
        f"{violation['expected']}, at `{violation['at']}`."
    )
    assert not RAN
