# SPDX-License-Identifier: Apache-2.0
"""What `effect` refuses of a handler itself, with the library's reason.

That is its form, its parameters, its annotations, its models and its docstring. What it refuses
of what is given beside a handler is in `test_handlers_given.py`.
"""

import functools
import wsgiref
from collections.abc import Callable
from decimal import Decimal
from typing import TYPE_CHECKING, Annotated

import pytest
from pydantic import BaseModel, ConfigDict, Field, JsonValue

from kinegraph import Example, Job, NotAnEffect, Takes, effect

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


class Counter:
    """A counter whose method is written as a handler is."""

    async def handle(self, job: Job, config: Order) -> Slip:
        """Order at the counter."""
        return Slip(slip_id=job.key + config.order_id)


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


class MarkedByTheClass(BaseModel):
    """A configuration whose position is marked by the class, and not by a member."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    order_id: Annotated[str, Takes]
    """The order."""


async def marked_by_the_class(job: Job, config: MarkedByTheClass) -> Slip:
    """Order by a position of no mark."""
    return Slip(slip_id=job.key + config.order_id)


def decorated(handler: object, **given: object) -> None:
    """Decorates a handler that an author may write, with what is given beside it.

    Either may be of a form that the type checker refuses, as `effect` refuses it too.
    """
    keywords: dict[str, object] = {"examples": EXAMPLES, **given}
    effect("shop.refund@1", **keywords)(handler)  # pyright: ignore[reportArgumentType] -- refused forms


# What a reason says of a name that an annotation reads, and where it is to be.
AT_THE_TOP = "at the top of its module, outside `if TYPE_CHECKING:`"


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
        pytest.param(Counter().handle, {}, "a handler is a function", id="a-method"),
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
            annotated("functools.partal"),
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
            annotated("EXAMPLES.nope"),
            {},
            "read `nope` of `tuple`, and `tuple` has no `nope`",
            id="a-holder-with-no-name",
        ),
        pytest.param(annotated("Order["), {}, "annotations cannot be read: ", id="not-python"),
        pytest.param(annotated("Order[int]"), {}, "annotations cannot be read: ", id="not-generic"),
        pytest.param(keyed, {}, "takes the `Job`", id="a-key"),
        pytest.param(loose, {}, "configuration is not a pydantic model", id="a-mapping"),
        pytest.param(loose_output, {}, "output is not a pydantic model", id="a-mapping-output"),
        pytest.param(open_config, {}, 'says `extra="forbid"`', id="open"),
        pytest.param(bare, {}, "`slip_id` has none", id="undescribed"),
        pytest.param(
            calls, {}, "Calls: a field's type has no JSON schema", id="configuration-not-json"
        ),
        pytest.param(held, {}, "Held: a field's type has no JSON schema", id="output-not-json"),
        pytest.param(
            priced, {}, "Priced: its schema holds a value that is not JSON", id="schema-not-json"
        ),
        pytest.param(
            marked_by_the_class, {}, "a position is marked by a member of `Takes`", id="the-class"
        ),
        pytest.param(
            deliver,
            {"examples": [Example(Delivery(to=Street(street_name="s")), Slip(slip_id="r"))]},
            "`street_name` has none",
            id="undescribed-inside",
        ),
        pytest.param(silent, {}, "in its handler's docstring", id="no-docstring"),
    ],
)
def test_a_handler_of_which_no_manifest_can_be_worked_out_is_refused(
    handler: object, given: dict[str, object], reason: str
) -> None:
    """A handler of which no manifest can be worked out is refused, in the library's words.

    Scenario: one fault of the handler at a time, each named by its case: its form and its
    parameters, its annotations, its models and their fields, and its docstring.

    Expected behavior:
    - each is refused as `NotAnEffect`, with its reason.
    """
    with pytest.raises(NotAnEffect, match=reason.replace("(", r"\(")):
        decorated(handler, **given)
