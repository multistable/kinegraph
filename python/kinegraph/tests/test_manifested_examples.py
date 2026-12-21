# SPDX-License-Identifier: Apache-2.0
"""How a kind's examples are written in its manifest, and each read back as a node would.

`kinegraph.manifested` writes them for `effect`. What `effect` works out besides is in
`test_handlers.py`.
"""

import json
from enum import Enum
from typing import Annotated, Literal

from pydantic import BaseModel, ConfigDict, Field

from kinegraph import Example, Job, effect


def same(written: object, expected: object) -> bool:
    """Returns whether two values are one JSON value, each number and each boolean of its type.

    The standard library writes `500` and `500.0`, `true` and `1`, and `-0.0` and `0` apart.
    """
    return json.dumps(written, sort_keys=True) == json.dumps(expected, sort_keys=True)


class Receipt(BaseModel):
    """What a kind gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    refund_id: str
    """The refund's id at the payment desk."""


class Tally(BaseModel):
    """What a tally takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    count: int
    """How many to count."""


def test_an_example_keeps_each_integer_as_it_is() -> None:
    """An example's integers are written as integers, one past 2**53 among them.

    Scenario: a kind whose configuration takes an integer has an example that gives it 2**53 + 1.

    Expected behavior:
    - the example's `with` holds 9007199254740993, an integer, and no other number.
    """

    @effect("shop.tally@1", examples=[Example(Tally(count=2**53 + 1), Receipt(refund_id="r"))])
    async def tally(job: Job, config: Tally) -> Receipt:
        """Count."""
        return Receipt(refund_id=f"{job.key}/{config.count}")

    stated = json.loads(tally.manifest())

    assert same(
        stated["examples"],
        [{"with": {"count": 9007199254740993}, "port": "main", "output": {"refund_id": "r"}}],
    )


class Color(Enum):
    """A color."""

    red = "red"


class Paint(BaseModel):
    """What a paint job takes, read strictly."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    color: Color
    """The color to paint with."""


def test_an_example_is_read_back_as_a_node_s_configuration_arrives() -> None:
    """An example's `with` is read back as JSON, as a node's configuration arrives.

    Scenario: a kind whose configuration is read strictly, and takes a member of an enumeration,
    has an example that gives it one.

    Expected behavior:
    - the kind is made, and its example's `with` holds the member's value.
    """

    @effect("shop.paint@1", examples=[Example(Paint(color=Color.red), Receipt(refund_id="r"))])
    async def paint(job: Job, config: Paint) -> Receipt:
        """Paint."""
        return Receipt(refund_id=job.key + config.color.value)

    assert json.loads(paint.manifest())["examples"][0]["with"] == {"color": "red"}


class Card(BaseModel):
    """Pay by card."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    method: Literal["card"] = "card"
    """How to pay."""
    last4: str
    """The card's last four digits."""


class Cash(BaseModel):
    """Pay in cash."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    method: Literal["cash"] = "cash"
    """How to pay."""


class Pay(BaseModel):
    """What a payment takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    by: Annotated[Card | Cash, Field(discriminator="method")]
    """How the payment is made."""
    tip_cents: int = 0
    """The tip, in cents, which is none where a node writes none."""


def test_an_example_writes_each_field_that_it_was_given_whole() -> None:
    """An example's `with` holds each field that was given, written whole, its defaults inside.

    Scenario: a kind whose configuration holds a union told apart by a tag, which each member
    leaves to its default, has an example that gives the union and not the tip.

    Expected behavior:
    - the kind is made: its example's `with` is read back by the union's tag;
    - `with` holds the union with its tag, and no tip.
    """

    @effect("shop.pay@1", examples=[Example(Pay(by=Card(last4="1234")), Receipt(refund_id="r"))])
    async def pay(job: Job, config: Pay) -> Receipt:
        """Pay."""
        return Receipt(refund_id=job.key + config.by.method)

    stated = json.loads(pay.manifest())

    assert same(stated["examples"][0]["with"], {"by": {"method": "card", "last4": "1234"}})
