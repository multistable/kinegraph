# SPDX-License-Identifier: Apache-2.0
"""What no manifest can state of a handler's models and of what is given beside it, refused.

That is the handler's annotations, its models' schemas, the kind's text, the keywords and the
examples, which `kinegraph.manifested` judges for `effect`. What `effect` refuses of the
handler's form and of its failures is in `test_handlers_refused.py`.
"""

import functools
import wsgiref
from collections.abc import Callable
from datetime import UTC, datetime
from decimal import Decimal
from typing import TYPE_CHECKING, Annotated, Literal

import pytest
from pydantic import BaseModel, BeforeValidator, ConfigDict, Field, JsonValue, computed_field

from kinegraph import Example, Job, NotAnEffect, StatedFailure

if TYPE_CHECKING:
    from kinegraph import Job as Ticket
from shop import KIND, Order, Slip, decorated, plain


async def ticketed(job: "Ticket", config: Order) -> Slip:
    """Order by a job whose class is imported for the type checker alone."""
    return Slip(slip_id=job.key + config.order_id)


def with_a_local_model() -> object:
    """Returns a handler whose configuration's model is local to this function.

    The handler names it by its text, as `from __future__ import annotations` names every
    annotation.
    """

    class Local(BaseModel):
        """A configuration that only this function sees."""

        model_config = ConfigDict(extra="forbid")

    async def local(job: Job, config: "Local") -> Slip:
        """Order by a local configuration."""
        return Slip(slip_id=job.key + str(config))

    return local


class Bare(BaseModel):
    """What a refund gives, with no word on its field."""

    slip_id: str


async def bare(job: Job, config: Order) -> Bare:
    """Order with a bare receipt."""
    return Bare(slip_id=job.key + config.order_id)


class Street(BaseModel):
    """A street, with no word on its field."""

    model_config = ConfigDict(extra="forbid")

    street_name: str


class Delivery(BaseModel):
    """What a delivery takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    to: Street
    """Where it goes."""


async def deliver(job: Job, config: Delivery) -> Slip:
    """Deliver."""
    return Slip(slip_id=job.key + config.to.street_name)


def annotated(text: str) -> object:
    """Returns a handler whose configuration is annotated by a text, which is read in this module.

    So `from __future__ import annotations` writes every annotation.
    """

    async def handler(job: Job, config: Order) -> Slip:
        """Order by the configuration that its annotation names."""
        return Slip(slip_id=job.key + config.order_id)

    handler.__annotations__["config"] = text
    return handler


class Calls(BaseModel):
    """A configuration that holds a function, which JSON does not write."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    then: Callable[[], None]
    """What to call."""


async def calls(job: Job, config: Calls) -> Slip:
    """Order and call."""
    config.then()
    return Slip(slip_id=job.key)


class Thing:
    """A class that pydantic holds as it is."""

    def __init__(self, name: str) -> None:
        """Makes a thing of a name."""
        self.name = name


class Held(BaseModel):
    """What an order gives, a thing that JSON does not write."""

    model_config = ConfigDict(arbitrary_types_allowed=True, use_attribute_docstrings=True)

    thing: Thing
    """The thing."""


async def held(job: Job, config: Order) -> Held:
    """Order a thing."""
    return Held(thing=Thing(job.key + config.order_id))


class Priced(BaseModel):
    """A configuration whose schema is given a decimal, which JSON does not write."""

    model_config = ConfigDict(
        extra="forbid",
        json_schema_extra={"x-cost": Decimal(1)},  # pyright: ignore[reportArgumentType] -- the refused form
        use_attribute_docstrings=True,
    )

    order_id: str
    """The order."""


async def priced(job: Job, config: Priced) -> Slip:
    """Order at a price."""
    return Slip(slip_id=job.key + config.order_id)


# What a reason says of a name that an annotation reads, and where it is to be.
AT_THE_TOP = "at the top of its module, outside `if TYPE_CHECKING:`"


class Other(BaseModel):
    """What an order gives, of another model."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    other_id: str
    """The id."""


class Stamped(BaseModel):
    """A configuration that writes a member that it does not read."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    order_id: str
    """The order."""

    @computed_field
    @property
    def stamp(self) -> str:
        """The order's stamp."""
        return self.order_id.upper()


async def stamped(job: Job, config: Stamped) -> Slip:
    """Order a stamped order."""
    return Slip(slip_id=job.key + config.stamp)


class Renamed(BaseModel):
    """A configuration whose field is read by one name and written by another."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    order_id: str = Field(validation_alias="orderId", serialization_alias="order")
    """The order."""


async def renamed(job: Job, config: Renamed) -> Slip:
    """Order a renamed order."""
    return Slip(slip_id=job.key + config.order_id)


class Shouted(StatedFailure):
    """A failure whose error type is not in its form."""

    error_type = "shop.Busy"


class Hidden(BaseModel):
    """A configuration that reads a member that it does not write."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    order_id: str = Field(exclude=True)
    """The order."""


async def hidden(job: Job, config: Hidden) -> Slip:
    """Order a hidden order."""
    return Slip(slip_id=job.key + config.order_id)


class Counted(BaseModel):
    """What a count takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    cents: Annotated[int, Field(ge=1)]
    """How many cents."""


async def counted(job: Job, config: Counted) -> Slip:
    """Count."""
    return Slip(slip_id=job.key + str(config.cents))


def _negated(value: JsonValue) -> JsonValue:
    """Reads each whole number of a line as its opposite, so that the model makes what it judges."""
    if not isinstance(value, dict):
        return value
    return {key: -held if isinstance(held, int) else held for key, held in value.items()}


class Limited(BaseModel):
    """A line, with the most that it refunds."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    limit: Annotated[int, Field(ge=0)]
    """The most that the line refunds, in cents."""


class Negated(BaseModel):
    """What a negated line takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    line: Annotated[Limited, BeforeValidator(_negated)]
    """The line, each of whose numbers is read as its opposite."""


async def negated(job: Job, config: Negated) -> Slip:
    """Refund a line, negated."""
    return Slip(slip_id=job.key + str(config.line.limit))


class Either(BaseModel):
    """What a count of cents or a code takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    v: Annotated[int, Field(ge=1)] | str
    """How many cents, a constrained whole number, or a code, a text."""


async def either(job: Job, config: Either) -> Slip:
    """Count, or read a code."""
    return Slip(slip_id=job.key + str(config.v))


class Emailed(BaseModel):
    """A notice sent by email, whose way is also the name of a field."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    type: Literal["email"]
    """The way that the notice is sent."""
    email: str
    """The address."""
    sent_at: Annotated[datetime, Field(ge=datetime(2000, 1, 1, tzinfo=UTC))]
    """When it was sent, this century."""


class Texted(BaseModel):
    """A notice sent by text message."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    type: Literal["sms"]
    """The way that the notice is sent."""
    phone: str
    """The number."""


class Noticed(BaseModel):
    """What a notice of a refund takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    notice: Annotated[Emailed | Texted, Field(discriminator="type")]
    """The notice, of the way that its `type` names."""


async def noticed(job: Job, config: Noticed) -> Slip:
    """Send a notice of a refund."""
    return Slip(slip_id=job.key + config.notice.type)


class Blob(BaseModel):
    """What a blob takes, or gives."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    data: bytes
    """The data."""


async def blob(job: Job, config: Blob) -> Slip:
    """Take a blob."""
    return Slip(slip_id=job.key + str(len(config.data)))


async def blobbed(job: Job, config: Order) -> Blob:
    """Give a blob."""
    return Blob(data=(job.key + config.order_id).encode())


# An email whose date its model does not read, sent last century.
LATE = Emailed.model_construct(
    type="email", email="desk@shop.invalid", sent_at=datetime(1999, 12, 31, tzinfo=UTC)
)


@pytest.mark.parametrize(
    ("handler", "given", "reason"),
    [
        pytest.param(
            ticketed,
            {},
            f"name `Ticket`, which is not a name of its module where the handler is decorated: "
            f"define or import it {AT_THE_TOP}",
            id="type-checking",
        ),
        pytest.param(
            with_a_local_model(), {}, "name `Local`, which is not a name of", id="local-model"
        ),
        pytest.param(
            annotated(f"{functools.__name__}.partal"),
            {},
            f"read `partal` of `functools`, and `functools` has no `partal` where the handler is "
            f"decorated: correct the name, or import the module that defines it {AT_THE_TOP}",
            id="misspelt",
        ),
        pytest.param(
            annotated(f"{wsgiref.__name__}.validate.Thing"),
            {},
            f"read `validate` of `wsgiref`, and `wsgiref` has no `validate` where the handler is "
            f"decorated: correct the name, or import the module that defines it {AT_THE_TOP}",
            id="not-imported",
        ),
        pytest.param(
            annotated("KIND.nope"),
            {},
            "read `nope` of `str`, and `str` has no `nope`",
            id="a-holder-with-no-name",
        ),
        pytest.param(annotated("Order["), {}, "annotations cannot be read: ", id="not-python"),
        pytest.param(annotated("Order[int]"), {}, "annotations cannot be read: ", id="not-generic"),
        pytest.param(bare, {}, "`slip_id` has none", id="undescribed"),
        pytest.param(
            calls, {}, "Calls: a field's type has no JSON schema", id="configuration-not-json"
        ),
        pytest.param(held, {}, "Held: a field's type has no JSON schema", id="output-not-json"),
        pytest.param(
            priced, {}, "Priced: its schema holds a value that is not JSON", id="schema-not-json"
        ),
        pytest.param(
            deliver,
            {"examples": [Example(Delivery(to=Street(street_name="s")), Slip(slip_id="r"))]},
            "`street_name` has none",
            id="undescribed-inside",
        ),
        pytest.param(plain, {"kind": "refund@1"}, KIND, id="no-namespace"),
        pytest.param(plain, {"kind": "shop.refund"}, KIND, id="no-version"),
        pytest.param(plain, {"kind": "shop.refund@"}, KIND, id="empty-version"),
        pytest.param(plain, {"kind": "shop.refund@1.0+b"}, KIND, id="version-form"),
        pytest.param(plain, {"kind": "Shop.refund@1"}, KIND, id="namespace-form"),
        pytest.param(plain, {"kind": ".refund@1"}, KIND, id="empty-namespace"),
        pytest.param(plain, {"kind": "shop.@1"}, KIND, id="empty-name"),
        pytest.param(plain, {"timeout_seconds": 0}, "1 at least", id="timeout"),
        pytest.param(
            plain, {"connection": "x"}, "`connection` is `required` or `optional`", id="connection"
        ),
        pytest.param(
            plain,
            {"connection": ["required"]},
            "`connection` is `required` or `optional`",
            id="connection-not-text",
        ),
        pytest.param(
            plain,
            {"retry": {"attempts": 0}},
            "the manifest does not pass its schema: ",
            id="what-the-schema-refuses",
        ),
        pytest.param(plain, {"failures": [Shouted]}, "two parts or more", id="error-type-form"),
        pytest.param(plain, {"examples": ()}, "one example at least", id="no-example"),
        pytest.param(
            plain,
            {"examples": [Example(Street(street_name="s"), Slip(slip_id="r"))]},
            "configuration is a `Order`",
            id="example-of-another-configuration",
        ),
        pytest.param(
            plain,
            {"examples": [Example(Order(order_id="o"), Other(other_id="r"))]},
            "output is a `Slip`",
            id="example-of-another-output",
        ),
        pytest.param(
            stamped,
            {"examples": [Example(Stamped(order_id="o"), Slip(slip_id="r"))]},
            "is not read by `Stamped` at `/stamp`",
            id="example-with-a-computed-field",
        ),
        pytest.param(
            renamed,
            {"examples": [Example(Renamed.model_validate({"orderId": "o"}), Slip(slip_id="r"))]},
            "is not read by `Renamed` at `/orderId`",
            id="example-with-two-aliases",
        ),
        pytest.param(
            hidden,
            {"examples": [Example(Hidden(order_id="o"), Slip(slip_id="r"))]},
            "is not read by `Hidden` at `/order_id`: Field required",
            id="example-without-an-excluded-field",
        ),
        pytest.param(
            counted,
            {"examples": [Example(Counted.model_construct(cents=0), Slip(slip_id="r"))]},
            "is not read by `Counted` at `/cents`: Input should be greater than or equal to 1",
            id="example-of-a-refused-value",
        ),
        pytest.param(
            either,
            {"examples": [Example(Either.model_construct(v=0), Slip(slip_id="r"))]},
            "is not read by `Either` at `/v`: ",
            id="example-of-a-value-no-member-of-a-union-reads",
        ),
        pytest.param(
            negated,
            {
                "examples": [
                    Example(Negated.model_construct(line=Limited(limit=5)), Slip(slip_id="r"))
                ]
            },
            "is not read by `Negated` at `/line/limit`: Input should be greater than or equal to 0",
            id="example-of-a-value-that-the-model-makes",
        ),
        pytest.param(
            noticed,
            {"examples": [Example(Noticed.model_construct(notice=LATE), Slip(slip_id="r"))]},
            "is not read by `Noticed` at `/notice/sent_at`: Input should be greater than or equal",
            id="example-of-a-union-whose-tag-is-a-field-s-name",
        ),
        pytest.param(
            blob,
            {"examples": [Example(Blob(data=b"\xff"), Slip(slip_id="r"))]},
            "an example cannot be written as JSON: ",
            id="example-configuration-not-json",
        ),
        pytest.param(
            blobbed,
            {"examples": [Example(Order(order_id="o"), Blob(data=b"\xff"))]},
            "an example cannot be written as JSON: ",
            id="example-output-not-json",
        ),
    ],
)
def test_what_no_manifest_can_state_is_refused(
    handler: object, given: dict[str, object], reason: str
) -> None:
    """What no manifest can state is refused where the handler is decorated, in the library's words.

    Scenario: one fault at a time, each named by its case: annotations that cannot be read, a
    model whose schema no manifest can state, the kind's text, the keywords, and the examples.

    Expected behavior:
    - each is refused as `NotAnEffect`, with the library's reason.
    """
    with pytest.raises(NotAnEffect, match=reason.replace("(", r"\(")):
        decorated(handler, **given)
