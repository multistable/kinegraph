# SPDX-License-Identifier: Apache-2.0
"""What a handler is written with, and the manifest that `effect` works out from it.

What `effect` refuses is in `test_handlers_refused.py` and `test_handlers_given.py`.
"""

import asyncio
import json
from decimal import Decimal
from enum import Enum
from pathlib import Path
from typing import Annotated

import jsonschema
import pytest
from pydantic import BaseModel, ConfigDict, Field

from kinegraph import Example, Job, StatedFailure, Takes, effect
from kinegraph.graphs.manifest import Retry

# The schema that every manifest passes.
SCHEMA = json.loads(
    (Path(__file__).parents[3] / "contracts/schemas/manifest.v1.json").read_text("utf-8")
)


def same(written: object, expected: object) -> bool:
    """Returns whether two values are one JSON value, each number and each boolean of its type.

    The standard library writes `500` and `500.0`, `true` and `1`, and `-0.0` and `0` apart.
    """
    return json.dumps(written, sort_keys=True) == json.dumps(expected, sort_keys=True)


class Refund(BaseModel):
    """What a refund takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    order_id: Annotated[str, Takes.expression]
    """The order to refund."""
    cents: Annotated[int, Field(ge=1), Takes.expression]
    """How much to refund, in cents."""
    note: Annotated[str, Takes.template] = ""
    """A note for the customer, which is empty where a node writes none."""


class Receipt(BaseModel):
    """What a refund gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    refund_id: str
    """The refund's id at the payment desk."""


class Busy(StatedFailure):
    """The payment desk is closed, and opens again."""

    error_type = "shop.busy"


EXAMPLES = (Example(Refund(order_id="o1", cents=500), Receipt(refund_id="r1")),)


@effect("shop.refund@1", examples=EXAMPLES, failures=[Busy], retry=Retry(attempts=3))
async def refund(job: Job, config: Refund) -> Receipt:
    """Refund an order at the shop's payment desk."""
    return Receipt(refund_id=f"{job.key}/{config.order_id}")


# The manifest of the example of manifest §1, with a description on each field and each model.
MANIFEST = {
    "shape": "effect",
    "manifest": 1,
    "kind": "shop.refund",
    "version": "1",
    "description": "Refund an order at the shop's payment desk.",
    "config": {
        "type": "object",
        "description": "What a refund takes.",
        "properties": {
            "order_id": {
                "type": "string",
                "x-takes": "expression",
                "description": "The order to refund.",
            },
            "cents": {
                "type": "integer",
                "minimum": 1,
                "x-takes": "expression",
                "description": "How much to refund, in cents.",
            },
            "note": {
                "type": "string",
                "x-takes": "template",
                "default": "",
                "description": "A note for the customer, which is empty where a node writes none.",
            },
        },
        "required": ["order_id", "cents"],
        "additionalProperties": False,
    },
    "ports": {
        "main": {
            "schema": {
                "type": "object",
                "description": "What a refund gives.",
                "properties": {
                    "refund_id": {
                        "type": "string",
                        "description": "The refund's id at the payment desk.",
                    }
                },
                "required": ["refund_id"],
            }
        }
    },
    "failures": {"shop.busy": {"description": "The payment desk is closed, and opens again."}},
    "retry": {"attempts": 3},
    "examples": [
        {"with": {"order_id": "o1", "cents": 500}, "port": "main", "output": {"refund_id": "r1"}}
    ],
}


def test_the_example_kind_states_what_its_code_says() -> None:
    """The manifest of manifest §1's example is worked out from its handler, and passes its schema.

    Scenario: the kind `shop.refund@1` is written as a handler, with its configuration, its output,
    a failure, its retry and an example, and its manifest is read back and validated against
    `contracts/schemas/manifest.v1.json`.

    Expected behavior:
    - the manifest is the page's example, with the descriptions, as a value;
    - it passes the schema;
    - the kind's name and version are those of the text that the handler was decorated with.
    """
    stated = json.loads(refund.manifest())

    assert same(stated, MANIFEST)
    jsonschema.validate(stated, SCHEMA)
    assert (refund.kind, refund.version) == ("shop.refund", "1")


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


def test_what_the_code_cannot_say_is_stated_by_keywords_and_nothing_else() -> None:
    """A kind's timeout and its connection come from keywords, and what is not given is left out.

    Scenario: a kind is decorated with `timeout_seconds` and `connection`, and states no failure
    and no retry.

    Expected behavior:
    - its manifest holds the timeout and the connection as given;
    - it holds no `failures` and no `retry`.
    """

    @effect("shop.slow@1", examples=EXAMPLES, timeout_seconds=60, connection="required")
    async def slow(job: Job, config: Refund) -> Receipt:
        """Refund slowly."""
        return Receipt(refund_id=job.key + config.order_id)

    stated = json.loads(slow.manifest())

    assert (stated["timeout_seconds"], stated["connection"]) == (60, "required")
    assert "failures" not in stated
    assert "retry" not in stated


def test_the_handler_does_its_work_for_a_job() -> None:
    """An effect is called as its handler is, with the job and the configuration.

    Scenario: the example kind is called with a job made from its key alone, and a configuration.

    Expected behavior:
    - it gives what its handler gives, which here names the job's key.
    """
    given = asyncio.run(refund(Job(key="k1"), Refund(order_id="o1", cents=500)))

    assert given == Receipt(refund_id="k1/o1")


class Address(BaseModel):
    """Where a parcel goes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    city: str
    """The city."""


class Parcel(BaseModel):
    """What a parcel takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    to: Annotated[Address, Takes.expression]
    """Where the parcel goes."""
    key: Annotated[str, Takes.secret]
    """The carrier's key."""
    labels: list[str] = []
    """The labels on the parcel, which a node writes as literals."""


def test_each_position_says_what_it_takes_and_its_schema_stands_whole() -> None:
    """A field's mark is its position's `x-takes`, and a model inside travels in the schema.

    Scenario: a kind whose configuration holds a model that takes an expression, a text that takes
    a secret alone, and a list with no mark, has its manifest worked out.

    Expected behavior:
    - the model's position names its definition and takes an expression, and the definition is in
      the configuration's own `$defs`;
    - the secret's position takes a secret, and the list holds no mark.
    """

    @effect(
        "shop.post@1",
        examples=[Example(Parcel(to=Address(city="Lyon"), key="k"), Receipt(refund_id="r"))],
    )
    async def post(job: Job, config: Parcel) -> Receipt:
        """Post a parcel."""
        return Receipt(refund_id=job.key + config.key)

    config = json.loads(post.manifest())["config"]

    assert config["properties"]["to"] == {
        "$ref": "#/$defs/Address",
        "x-takes": "expression",
        "description": "Where the parcel goes.",
    }
    assert config["$defs"]["Address"]["required"] == ["city"]
    assert config["properties"]["key"]["x-takes"] == "secret"
    assert "x-takes" not in config["properties"]["labels"]


class Fee(BaseModel):
    """What a fee takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    amount: Annotated[Decimal, Takes.expression]
    """The amount to charge."""


class Charged(BaseModel):
    """What a fee gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    amount: Decimal
    """The amount charged."""


def test_a_configuration_states_what_is_read_and_an_output_what_is_written() -> None:
    """A configuration's schema says what its model reads, and an output's what its model writes.

    Scenario: a kind that takes a decimal amount and gives one has its manifest worked out, as
    pydantic reads a decimal from a number or a text, and writes it as a text.

    Expected behavior:
    - the configuration's amount takes a number or a text;
    - the output's amount is a text;
    - the manifest passes its schema.
    """

    @effect(
        "shop.fee@1", examples=[Example(Fee(amount=Decimal("1.5")), Charged(amount=Decimal(1)))]
    )
    async def fee(job: Job, config: Fee) -> Charged:
        """Charge a fee."""
        return Charged(amount=config.amount + len(job.key))

    stated = json.loads(fee.manifest())

    assert stated["config"]["properties"]["amount"]["anyOf"] == [
        {"type": "number"},
        {"type": "string"},
    ]
    assert stated["ports"]["main"]["schema"]["properties"]["amount"]["type"] == "string"
    jsonschema.validate(stated, SCHEMA)


class Late(StatedFailure):
    """The parcel missed the carrier's last round.

    It goes with the next.
    """

    error_type = "shop.late"

    class Details(BaseModel):
        """When the next round is."""

        model_config = ConfigDict(use_attribute_docstrings=True)

        next_round: str
        """The instant of the next round."""
        fee: Decimal
        """What the next round costs."""


def test_a_failure_is_stated_with_the_schema_of_its_details() -> None:
    """A stated failure's details are worked out from its model, and a raised one holds them.

    Scenario: a kind states a failure whose class holds a model of its details, and the failure is
    raised with details.

    Expected behavior:
    - the manifest states the failure with its description, its docstring with the indent of its
      lines taken off, and its details' schema, as the model writes them, so a decimal is a text;
    - the raised failure holds its error type, its message, its details and whether another
      attempt could help.
    """

    @effect("shop.late@1", examples=EXAMPLES, failures=[Late])
    async def late(job: Job, config: Refund) -> Receipt:
        """Post a parcel late."""
        details = Late.Details(next_round="t", fee=Decimal(1))
        raise Late(job.key + config.order_id, retryable=True, details=details)

    stated = json.loads(late.manifest())["failures"]["shop.late"]
    with pytest.raises(Late) as raised:
        asyncio.run(late(Job(key="k"), Refund(order_id="o", cents=1)))

    assert (
        stated["description"]
        == "The parcel missed the carrier's last round.\n\nIt goes with the next."
    )
    assert stated["details"]["required"] == ["next_round", "fee"]
    assert stated["details"]["properties"]["fee"]["type"] == "string"
    assert (raised.value.error_type, raised.value.message, raised.value.retryable) == (
        "shop.late",
        "ko",
        True,
    )
    assert raised.value.details == Late.Details(next_round="t", fee=Decimal(1))


class Line(BaseModel):
    """A line of a basket."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    item_id: str = Field(alias="item")
    """The item's id."""


class Basket(BaseModel):
    """What a basket takes."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    first_line: Annotated[Line, Takes.expression] = Field(alias="first")
    """The basket's first line."""


class Total(BaseModel):
    """What a basket gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    sum_cents: int = Field(alias="sum")
    """The sum, in cents."""
    last_line: Line = Field(alias="last")
    """The basket's last line."""


def test_each_member_is_stated_by_its_name_in_the_schema_inside_models_too() -> None:
    """A field is written by its alias, a model inside has no title, and both may be positional.

    Scenario: a handler that takes its two parameters by position alone, and whose configuration
    and output each have a field with an alias and a model inside with another, has its manifest
    worked out, and is called.

    Expected behavior:
    - the example's `with` and `output` hold each member by its alias;
    - the example's output passes its port's schema;
    - no model in a schema's `$defs` has a title;
    - the handler does its work.
    """
    basket_example = Example(Basket(first=Line(item="i1")), Total(sum=1, last=Line(item="i2")))

    @effect("shop.basket@1", examples=[basket_example])
    async def basket(job: Job, config: Basket, /) -> Total:
        """Total a basket."""
        return Total(sum=len(job.key), last=config.first_line)

    stated = json.loads(basket.manifest())
    port = stated["ports"]["main"]["schema"]
    given = asyncio.run(basket(Job(key="k"), Basket(first=Line(item="i3"))))

    assert same(
        stated["examples"],
        [
            {
                "with": {"first": {"item": "i1"}},
                "port": "main",
                "output": {"sum": 1, "last": {"item": "i2"}},
            }
        ],
    )
    jsonschema.validate(stated["examples"][0]["output"], port)
    assert [
        model
        for model in [*stated["config"]["$defs"].values(), *port["$defs"].values()]
        if "title" in model
    ] == []
    assert given == Total(sum=1, last=Line(item="i3"))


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
