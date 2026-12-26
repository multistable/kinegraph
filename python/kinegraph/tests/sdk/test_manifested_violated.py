# SPDX-License-Identifier: Apache-2.0
"""The place where a configuration that its model refuses is at, as an attempt's failure says it."""

import asyncio
import json
from datetime import UTC, datetime
from decimal import Decimal
from typing import Annotated, Literal, Self

import pytest
from pydantic import (
    BaseModel,
    BeforeValidator,
    ConfigDict,
    Field,
    JsonValue,
    ValidationError,
    model_validator,
)
from shop import GIVEN, Reimbursed, Reimbursement, handed, same, settled

from kinegraph import Effect, Example, Job, Takes, effect
from kinegraph.formats.runs.calls import Found
from kinegraph.sdk.manifested import violation_of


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


def _split(value: object) -> object:
    """Reads lines given as one text, split at its commas."""
    return value.split(",") if isinstance(value, str) else value


def _limit(value: object) -> object:
    """Reads a limit of 0 as none, and one given as text as a decimal, neither a whole number."""
    if value == 0:
        return None
    return Decimal(value) if isinstance(value, str) else value


class Line(BaseModel):
    """A line of the order."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    limit: Annotated[int, BeforeValidator(_limit)]
    """The most that the line pays back, in cents."""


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


class Itemized(Reimbursement):
    """What a reimbursement takes line by line, which takes no value but of its field's type."""

    lines: Annotated[list[int], Takes.expression] = Field(default_factory=list[int])
    """The cents of each line to reimburse."""
    limits: Annotated[dict[str, int], Takes.expression] = Field(default_factory=dict[str, int])
    """The most that each desk pays back, in cents."""
    either: Annotated[int | str, Takes.expression] = 0
    """A number or a text."""
    when: Annotated[list[datetime] | int, Takes.expression] = 0
    """The instants of the reimbursement's lines, or how many there are."""
    notice: Annotated[Email | Sms, Field(discriminator="type")] | None = None
    """How the buyer is told."""
    pair: tuple[int, int] = (0, 0)
    """The first and the last line."""
    boxes: list[list[int]] = Field(default_factory=list[list[int]])
    """The grams of each parcel of each box."""
    cents: Annotated[int, BeforeValidator(_in_cents)] = 0
    """The amount, which may be given as text in units."""
    line: Line | None = None
    """The line to reimburse."""
    limit: int | None = None
    """The most that the reimbursement pays back, in cents, or none."""
    gift: Gift | None = None
    """The gift that came with the order."""
    wrapped: bool = False
    """Whether what is sent back is wrapped as a gift."""
    box: Box | None = None
    """The box to send back."""
    parcel: dict[str, int] = Field(default_factory=dict[str, int])
    """The grams of each parcel sent back alone, by its name."""
    by_line: dict[int, str] = Field(default_factory=dict[int, str])
    """A note for each line, by its number."""
    parts: Annotated[list[int], BeforeValidator(_split)] = Field(default_factory=list[int])
    """The cents of each part, which may be given as one text."""


class Paired(Reimbursement):
    """What a reimbursement takes, whose own model refuses an order paid before it was made."""

    made_at: datetime | None = None
    """When the order was made, which is never after it was paid."""

    @model_validator(mode="after")
    def _paid_after_it_was_made(self) -> Self:
        """Refuses the configuration as a whole where the order was paid before it was made."""
        if self.made_at is not None and self.made_at > self.paid_at:
            message = "an order is paid after it is made"
            raise ValueError(message)
        return self


# Whether a handler ran.
RAN: list[Reimbursement] = []


# What the example reimbursement gives.
REIMBURSED = Reimbursed(reimbursement_id="r1", paidAt=datetime(2026, 12, 1, 9, 30, tzinfo=UTC))


@effect(
    "shop.reimburse@1",
    examples=[Example(Itemized.model_validate_json(json.dumps(GIVEN)), REIMBURSED)],
)
async def reimburse(job: Job, config: Itemized) -> Reimbursed:
    """Reimburse an order at the shop's payment desk."""
    RAN.append(config)
    return Reimbursed(reimbursement_id=job.key, paidAt=config.paid_at)


@effect(
    "shop.reimburse@1",
    examples=[Example(Paired.model_validate_json(json.dumps(GIVEN)), REIMBURSED)],
)
async def reimburse_paired(job: Job, config: Paired) -> Reimbursed:
    """Reimburse an order at the shop's payment desk, once it was paid after it was made."""
    RAN.append(config)
    return Reimbursed(reimbursement_id=job.key, paidAt=config.paid_at)


@pytest.fixture(autouse=True)
def fresh() -> None:
    """Clears what the handler ran with."""
    RAN.clear()


@pytest.mark.parametrize(
    ("config", "violation", "kind"),
    [
        pytest.param(
            {"paid_at": "2026-12-01T09:30:00Z"},
            {"at": "/order_id", "expected": "Field required", "found": "missing"},
            reimburse,
            id="missing",
        ),
        pytest.param(
            {**GIVEN, "order_id": 7},
            {"at": "/order_id", "expected": "Input should be a valid string", "found": "number"},
            reimburse,
            id="of-another-kind",
        ),
        pytest.param(
            {**GIVEN, "paid_at": "today"},
            {
                "at": "/paid_at",
                "expected": "a value that the type's own reader takes",
                "found": "string",
            },
            reimburse,
            id="not-an-instant",
        ),
        pytest.param(
            {**GIVEN, "order_id": False},
            {"at": "/order_id", "expected": "Input should be a valid string", "found": "boolean"},
            reimburse,
            id="a-boolean",
        ),
        pytest.param(
            {**GIVEN, "note": None},
            {"at": "/note", "expected": "Extra inputs are not permitted", "found": "null"},
            reimburse,
            id="unknown-key",
        ),
        pytest.param(
            {**GIVEN, "lines": [500, 2.5]},
            {"at": "/lines/1", "expected": "Input should be a valid integer", "found": "number"},
            reimburse,
            id="in-a-list",
        ),
        pytest.param(
            {**GIVEN, "boxes": [[500, 600, 2.5]]},
            {"at": "/boxes/0/2", "expected": "Input should be a valid integer", "found": "number"},
            reimburse,
            id="in-a-list-of-lists",
        ),
        pytest.param(
            {**GIVEN, "pair": [1]},
            {"at": "/pair/1", "expected": "Field required", "found": "missing"},
            reimburse,
            id="a-missing-item-of-a-list",
        ),
        pytest.param(
            {**GIVEN, "limits": {"desk/a~b": [1]}},
            {
                "at": "/limits/desk~1a~0b",
                "expected": "Input should be a valid integer",
                "found": "array",
            },
            reimburse,
            id="a-key-that-a-pointer-escapes",
        ),
        pytest.param(
            {**GIVEN, "either": {}},
            {"at": "/either", "expected": "Input should be a valid integer", "found": "object"},
            reimburse,
            id="in-a-union",
        ),
        pytest.param(
            {**GIVEN, "when": ["2026-12-01T09:30:00Z", "today"]},
            {
                "at": "/when/1",
                "expected": "a value that the type's own reader takes",
                "found": "string",
            },
            reimburse,
            id="in-a-union-over-a-list",
        ),
        pytest.param(
            {**GIVEN, "notice": {"type": "email", "email": "a@example.com", "sent_at": "today"}},
            {
                "at": "/notice/sent_at",
                "expected": "a value that the type's own reader takes",
                "found": "string",
            },
            reimburse,
            id="in-a-tagged-union-whose-tag-names-a-key",
        ),
        pytest.param(
            {**GIVEN, "notice": {"type": "email", "email": "a@example.com"}},
            {"at": "/notice/sent_at", "expected": "Field required", "found": "missing"},
            reimburse,
            id="missing-in-a-tagged-union-whose-tag-names-a-key",
        ),
        pytest.param(
            {**GIVEN, "notice": {"type": "email", "email": "today", "sent_at": "today"}},
            {
                "at": "/notice/sent_at",
                "expected": "a value that the type's own reader takes",
                "found": "string",
            },
            reimburse,
            id="where-two-places-hold-equal-values",
        ),
        pytest.param(
            {**GIVEN, "cents": "1.5"},
            {"at": "/cents", "expected": "Input should be a valid integer", "found": "string"},
            reimburse,
            id="of-a-value-that-the-model-made",
        ),
        pytest.param(
            {**GIVEN, "line": {"limit": "5"}, "limit": None},
            {"at": "/line/limit", "expected": "Input should be a valid integer", "found": "string"},
            reimburse,
            id="of-a-value-that-the-model-made-beside-a-null",
        ),
        pytest.param(
            {**GIVEN, "line": {"limit": 0}, "limit": None},
            {"at": "/line/limit", "expected": "Input should be a valid integer", "found": "number"},
            reimburse,
            id="of-a-value-that-the-model-made-equal-to-another-place",
        ),
        pytest.param(
            {**GIVEN, "gift": {"wrapped": 1}, "wrapped": True},
            {
                "at": "/gift/wrapped",
                "expected": "Input should be a valid boolean",
                "found": "number",
            },
            reimburse,
            id="beside-a-value-that-python-takes-as-equal",
        ),
        pytest.param(
            {**GIVEN, "box": {"parcel": {}}, "parcel": {}},
            {"at": "/box/parcel/grams", "expected": "Field required", "found": "missing"},
            reimburse,
            id="missing-where-two-places-hold-equal-values",
        ),
        pytest.param(
            {**GIVEN, "by_line": {"x": "a"}},
            {
                "at": "/by_line",
                "expected": "Input should be a valid integer, unable to parse string as an integer",
                "found": "object",
            },
            reimburse,
            id="a-key-that-the-model-refuses",
        ),
        pytest.param(
            {**GIVEN, "by_line": {"order_id": "a"}, "order_id": "order_id"},
            {
                "at": "/by_line",
                "expected": "Input should be a valid integer, unable to parse string as an integer",
                "found": "object",
            },
            reimburse,
            id="a-key-that-the-model-refuses-whose-text-another-place-holds",
        ),
        pytest.param(
            {**GIVEN, "parts": "500,x"},
            {"at": "/parts", "expected": "Input should be a valid integer", "found": "string"},
            reimburse,
            id="inside-a-value-that-the-model-made",
        ),
        pytest.param(
            {**GIVEN, "made_at": "2026-12-02T09:30:00Z"},
            {
                "at": "",
                "expected": "a value that the type's own reader takes",
                "found": "object",
            },
            reimburse_paired,
            id="the-whole-configuration-that-its-model-refuses",
        ),
    ],
)
def test_a_configuration_that_its_model_refuses_fails_the_attempt_with_its_violation(
    config: dict[str, JsonValue],
    violation: dict[str, str],
    kind: Effect[Itemized, Reimbursed] | Effect[Paired, Reimbursed],
) -> None:
    """A configuration that its model refuses fails the attempt, and no handler runs.

    Scenario: the attempt is handed a configuration that the model refuses at one place, where
    pydantic's place names a union's member, a tag that names a key, a value that the model made,
    a place inside one, or a key that it refuses, and where other places hold a value equal to
    the one refused; and one that a model of its own validator refuses as a whole.

    Expected behavior:
    - the attempt fails with `given.violated`, which another attempt may mend;
    - its details are the violation: the fault's own place, as a JSON Pointer counted from
      `given`, under `config`, into the configuration as it arrived, or for a key that the model
      refuses, the object that holds it, and for a place inside a value that the model made, the
      deepest place above it that the configuration holds, and never a place beside the fault,
      and for the whole configuration `config` itself; what was expected; and the kind of what
      the place holds;
    - its message names the kind, what was expected and the place;
    - the body holds the job's key and the attempt's number, and passes its definition;
    - the handler does not run.
    """
    body = settled(asyncio.run(kind.attempt(handed(config))))

    failure = body["failure"]
    assert isinstance(failure, dict)
    message = failure.pop("message")
    given = {**violation, "at": "/config" + violation["at"]}
    failed = {"type": "given.violated", "details": given, "retryable": True}
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "failure": failed})
    assert message == (
        "The configuration is refused by the model of `shop.reimburse@1`: "
        f"{given['expected']}, at `{given['at']}`."
    )
    assert not RAN


class Defaulted(BaseModel):
    """A count whose default its model refuses, which no kind with an example can have."""

    count: int = Field(default="none", validate_default=True)
    """The count."""


def test_a_place_that_the_configuration_does_not_hold_is_cut_to_one_that_it_does() -> None:
    """A fault at a place that the configuration does not hold is said at the deepest that it does.

    Scenario: a model whose default it refuses reads a configuration that gives no count, so
    pydantic names the place of the count, which the configuration does not hold.

    Expected behavior:
    - the violation stands at the whole configuration, an object, and not at a place that the
      configuration does not have.
    """
    with pytest.raises(ValidationError) as raised:
        Defaulted.model_validate_json("{}")

    violation = violation_of(raised.value, {}, Defaulted.__pydantic_core_schema__)

    assert (violation.at, violation.found) == ("", Found.object)
