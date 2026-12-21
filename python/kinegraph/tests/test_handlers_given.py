# SPDX-License-Identifier: Apache-2.0
"""What `effect` refuses of what is given beside a handler, with the library's reason.

That is the kind's text, the keywords, the failures and the examples. What it refuses of a handler
itself is in `test_handlers_refused.py`.
"""

from typing import Annotated

import pytest
from pydantic import BaseModel, ConfigDict, Field, computed_field

from kinegraph import Example, Job, NotAnEffect, StatedFailure, Takes, effect


class Order(BaseModel):
    """What an order takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    order_id: Annotated[str, Takes.expression]
    """The order."""


class Slip(BaseModel):
    """What an order gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    slip_id: str
    """The slip's id."""


class Busy(StatedFailure):
    """The desk is closed."""

    error_type = "shop.busy"


EXAMPLES = (Example(Order(order_id="o1"), Slip(slip_id="s1")),)


async def plain(job: Job, config: Order) -> Slip:
    """Order an order."""
    return Slip(slip_id=job.key + config.order_id)


class Street(BaseModel):
    """A street."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    street_name: str
    """The street's name."""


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


class Elsewhere(StatedFailure):
    """A failure in another namespace."""

    error_type = "billing.busy"


class Shouted(StatedFailure):
    """A failure whose error type is not in its form."""

    error_type = "shop.Busy"


class Unnamed(StatedFailure):
    """A failure that names no error type."""


class Unsaid(StatedFailure):  # noqa: D101 -- a failure with no description is what is refused
    error_type = "shop.unsaid"


class Louder(Busy):  # noqa: D101 -- a docstring that is only its parent's is what is refused
    error_type = "shop.louder"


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


def decorated(handler: object, **given: object) -> None:
    """Decorates a handler, with what is given beside it.

    What is given may be of a form that the type checker refuses, as `effect` refuses it too.
    """
    keywords: dict[str, object] = {"examples": EXAMPLES, **given}
    kind = str(keywords.pop("kind", "shop.refund@1"))
    effect(kind, **keywords)(handler)  # pyright: ignore[reportArgumentType] -- refused forms


# What a node writes for its kind, and why a kind is refused that is not written so.
KIND = "as in `shop.refund@1`"


@pytest.mark.parametrize(
    ("handler", "given", "reason"),
    [
        pytest.param(plain, {"kind": "refund@1"}, KIND, id="no-namespace"),
        pytest.param(plain, {"kind": "shop.refund"}, KIND, id="no-version"),
        pytest.param(plain, {"kind": "shop.refund@"}, KIND, id="empty-version"),
        pytest.param(plain, {"kind": "shop.refund@1.0+b"}, KIND, id="version-form"),
        pytest.param(plain, {"kind": "Shop.refund@1"}, KIND, id="namespace-form"),
        pytest.param(plain, {"kind": ".refund@1"}, KIND, id="empty-namespace"),
        pytest.param(plain, {"kind": "shop.@1"}, KIND, id="empty-name"),
        pytest.param(
            plain, {"kind": "Shop.refund@1", "failures": [Busy]}, KIND, id="kind-before-failures"
        ),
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
        pytest.param(plain, {"failures": [Unnamed]}, "in `error_type`", id="no-error-type"),
        pytest.param(plain, {"failures": [Elsewhere]}, "opens with its namespace", id="elsewhere"),
        pytest.param(plain, {"failures": [Busy, Busy]}, "is stated twice", id="stated-twice"),
        pytest.param(
            plain,
            {"failures": [Busy("m", retryable=True)]},
            "a failure is stated by its class",
            id="an-instance",
        ),
        pytest.param(
            plain, {"failures": [Unsaid]}, "a docstring of its own", id="undescribed-failure"
        ),
        pytest.param(
            plain, {"failures": [Louder]}, "a docstring of its own", id="parent-docstring"
        ),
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
            "is not read by `Stamped` at `stamp`",
            id="example-with-a-computed-field",
        ),
        pytest.param(
            renamed,
            {"examples": [Example(Renamed.model_validate({"orderId": "o"}), Slip(slip_id="r"))]},
            "is not read by `Renamed` at `orderId`",
            id="example-with-two-aliases",
        ),
        pytest.param(
            hidden,
            {"examples": [Example(Hidden(order_id="o"), Slip(slip_id="r"))]},
            "is not read by `Hidden` at `order_id`: Field required",
            id="example-without-an-excluded-field",
        ),
        pytest.param(
            counted,
            {"examples": [Example(Counted.model_construct(cents=0), Slip(slip_id="r"))]},
            "is not read by `Counted` at `cents`: Input should be greater than or equal to 1",
            id="example-of-a-refused-value",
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
def test_what_is_given_beside_a_handler_of_no_manifest_is_refused(
    handler: object, given: dict[str, object], reason: str
) -> None:
    """What is given beside a handler, of which no manifest can be worked out, is refused.

    Scenario: one fault at a time, each named by its case: the kind's text, the keywords, the
    failures and the examples.

    Expected behavior:
    - each is refused as `NotAnEffect`, with the library's reason.
    """
    with pytest.raises(NotAnEffect, match=reason.replace("(", r"\(")):
        decorated(handler, **given)
