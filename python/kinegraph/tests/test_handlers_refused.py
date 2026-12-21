# SPDX-License-Identifier: Apache-2.0
"""What `effect` refuses, with the library's reason: each case of which no manifest is worked out.

The cases are many, so they stand beside `test_handlers.py`, which holds what `effect` works out,
as one file would pass 500 lines.
"""

import functools
from typing import TYPE_CHECKING, Annotated

import pytest
from pydantic import BaseModel, ConfigDict, Field, JsonValue, computed_field

from kinegraph import Example, Job, NotAnEffect, StatedFailure, Takes, effect

if TYPE_CHECKING:
    from kinegraph import Job as Ticket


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


def sync(job: Job, config: Order) -> Slip:
    """Order at once."""
    return Slip(slip_id=job.key + config.order_id)


async def plain(job: Job, config: Order) -> Slip:
    """Order an order."""
    return Slip(slip_id=job.key + config.order_id)


class Desk:
    """A desk whose instances are called as a handler is."""

    async def __call__(self, job: Job, config: Order) -> Slip:
        """Order at the desk."""
        return Slip(slip_id=job.key + config.order_id)


async def lone(config: Order) -> Slip:
    """Order with no job."""
    return Slip(slip_id=config.order_id)


async def keyword_config(job: Job, *, config: Order) -> Slip:
    """Order by a keyword."""
    return Slip(slip_id=job.key + config.order_id)


async def keywords_alone(*, job: Job, config: Order) -> Slip:
    """Order by keywords alone."""
    return Slip(slip_id=job.key + config.order_id)


async def variadic(*jobs: Job, **configs: Order) -> Slip:
    """Order by any number of each."""
    return Slip(slip_id=str(len(jobs) + len(configs)))


async def variadic_configs(job: Job, *configs: Order) -> Slip:
    """Order by any number of configurations."""
    return Slip(slip_id=job.key + str(len(configs)))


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


async def keyed(key: str, config: Order) -> Slip:
    """Order by a key."""
    return Slip(slip_id=key + config.order_id)


async def loose(job: Job, config: dict[str, JsonValue]) -> Slip:
    """Order by a mapping."""
    return Slip(slip_id=job.key + str(config))


async def loose_output(job: Job, config: Order) -> dict[str, str]:
    """Order into a mapping."""
    return {"slip_id": job.key + config.order_id}


class Open(BaseModel):
    """A configuration that takes any key."""

    order_id: str = Field(description="The order.")


async def open_config(job: Job, config: Open) -> Slip:
    """Order by an open configuration."""
    return Slip(slip_id=job.key + config.order_id)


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


async def silent(job: Job, config: Order) -> Slip:  # noqa: D103 -- no description is refused
    return Slip(slip_id=job.key + config.order_id)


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


def decorated(handler: object, **given: object) -> None:
    """Decorates a handler that an author may write, with what is given beside it.

    Either may be of a form that the type checker refuses, as `effect` refuses it too.
    """
    keywords: dict[str, object] = {"examples": EXAMPLES, **given}
    kind = str(keywords.pop("kind", "shop.refund@1"))
    effect(kind, **keywords)(handler)  # pyright: ignore[reportArgumentType] -- refused forms


# What a node writes for its kind, and why a kind is refused that is not written so.
KIND = "as in `shop.refund@1`"


@pytest.mark.parametrize(
    ("handler", "given", "reason"),
    [
        pytest.param(sync, {}, "is an `async def`", id="not-async"),
        pytest.param(functools.partial(plain), {}, "a handler is a function", id="a-partial"),
        pytest.param(Desk(), {}, "a handler is a function", id="a-callable"),
        pytest.param(lone, {}, "and then its configuration", id="one-parameter"),
        pytest.param(keyword_config, {}, "`config` is not a positional", id="keyword-config"),
        pytest.param(keywords_alone, {}, "`job` is not a positional", id="keywords-alone"),
        pytest.param(variadic, {}, "`jobs` is not a positional", id="variadic"),
        pytest.param(variadic_configs, {}, "`configs` is not a positional", id="variadic-configs"),
        pytest.param(ticketed, {}, "name `Ticket`, which cannot be imported", id="type-checking"),
        pytest.param(with_a_local_model(), {}, "name `Local`, which cannot be", id="local-model"),
        pytest.param(keyed, {}, "takes the `Job`", id="a-key"),
        pytest.param(loose, {}, "configuration is not a pydantic model", id="a-mapping"),
        pytest.param(loose_output, {}, "output is not a pydantic model", id="a-mapping-output"),
        pytest.param(open_config, {}, 'says `extra="forbid"`', id="open"),
        pytest.param(bare, {}, "`slip_id` has none", id="undescribed"),
        pytest.param(
            deliver,
            {"examples": [Example(Delivery(to=Street(street_name="s")), Slip(slip_id="r"))]},
            "`street_name` has none",
            id="undescribed-inside",
        ),
        pytest.param(silent, {}, "in its handler's docstring", id="no-docstring"),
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
            {"retry": {"attempts": 0}},
            "the manifest does not pass its schema: ",
            id="what-the-schema-refuses",
        ),
        pytest.param(plain, {"failures": [Shouted]}, "two parts or more", id="error-type-form"),
        pytest.param(plain, {"failures": [Unnamed]}, "in `error_type`", id="no-error-type"),
        pytest.param(plain, {"failures": [Elsewhere]}, "opens with its namespace", id="elsewhere"),
        pytest.param(plain, {"failures": [Busy, Busy]}, "is stated twice", id="stated-twice"),
        pytest.param(
            plain, {"failures": [Unsaid]}, "a docstring of its own", id="undescribed-failure"
        ),
        pytest.param(
            plain, {"failures": [Louder]}, "a docstring of its own", id="parent-docstring"
        ),
        pytest.param(plain, {"examples": ()}, "one example at least", id="no-example"),
        pytest.param(
            plain,
            {"examples": [Example(Delivery(to=Street(street_name="s")), Slip(slip_id="r"))]},
            "configuration is a `Order`",
            id="example-of-another-configuration",
        ),
        pytest.param(
            plain,
            {"examples": [Example(Order(order_id="o"), Bare(slip_id="r"))]},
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
    ],
)
def test_a_handler_of_which_no_manifest_can_be_worked_out_is_refused(
    handler: object, given: dict[str, object], reason: str
) -> None:
    """A handler of which no manifest can be worked out is refused, in the library's words.

    Scenario: one fault at a time, each named by its case: the handler's form and its parameters,
    its annotations, its models, its docstring, the kind's text, the keywords, the failures, and
    the examples.

    Expected behavior:
    - each is refused as `NotAnEffect`, with its reason.
    """
    with pytest.raises(NotAnEffect, match=reason.replace("(", r"\(")):
        decorated(handler, **given)
