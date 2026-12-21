# SPDX-License-Identifier: Apache-2.0
"""What `effect` refuses of a handler and of the failures given beside it, in the library's words.

That is the handler's form, its parameters, its models, its docstring and the marks of its
positions, and each failure that it states. What `kinegraph.manifested` refuses, of the handler's
annotations and schemas and of the rest that is given beside it, is in
`test_manifested_refused.py`.
"""

import functools
from typing import Annotated

import pytest
from pydantic import BaseModel, ConfigDict, Field, JsonValue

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


async def silent(job: Job, config: Order) -> Slip:  # noqa: D103 -- no description is refused
    return Slip(slip_id=job.key + config.order_id)


class Counter:
    """A counter whose method is written as a handler is."""

    async def handle(self, job: Job, config: Order) -> Slip:
        """Order at the counter."""
        return Slip(slip_id=job.key + config.order_id)


class MarkedByTheClass(BaseModel):
    """A configuration whose position is marked by the class, and not by a member."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    order_id: Annotated[str, Takes]
    """The order."""


async def marked_by_the_class(job: Job, config: MarkedByTheClass) -> Slip:
    """Order by a position of no mark."""
    return Slip(slip_id=job.key + config.order_id)


class Busy(StatedFailure):
    """The desk is closed."""

    error_type = "shop.busy"


class Elsewhere(StatedFailure):
    """A failure in another namespace."""

    error_type = "billing.busy"


class Unnamed(StatedFailure):
    """A failure that names no error type."""


class Unsaid(StatedFailure):  # noqa: D101 -- a failure with no description is what is refused
    error_type = "shop.unsaid"


class Louder(Busy):  # noqa: D101 -- a docstring that is only its parent's is what is refused
    error_type = "shop.louder"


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
        pytest.param(sync, {}, "is an `async def`", id="not-async"),
        pytest.param(functools.partial(plain), {}, "a handler is a function", id="a-partial"),
        pytest.param(Desk(), {}, "a handler is a function", id="a-callable"),
        pytest.param(lone, {}, "and then its configuration", id="one-parameter"),
        pytest.param(keyword_config, {}, "`config` is not a positional", id="keyword-config"),
        pytest.param(keywords_alone, {}, "`job` is not a positional", id="keywords-alone"),
        pytest.param(variadic, {}, "`jobs` is not a positional", id="variadic"),
        pytest.param(variadic_configs, {}, "`configs` is not a positional", id="variadic-configs"),
        pytest.param(Counter().handle, {}, "a handler is a function", id="a-method"),
        pytest.param(keyed, {}, "takes the `Job`", id="a-key"),
        pytest.param(loose, {}, "configuration is not a pydantic model", id="a-mapping"),
        pytest.param(loose_output, {}, "output is not a pydantic model", id="a-mapping-output"),
        pytest.param(open_config, {}, 'says `extra="forbid"`', id="open"),
        pytest.param(
            marked_by_the_class, {}, "a position is marked by a member of `Takes`", id="the-class"
        ),
        pytest.param(silent, {}, "in its handler's docstring", id="no-docstring"),
        pytest.param(
            plain, {"kind": "Shop.refund@1", "failures": [Busy]}, KIND, id="kind-before-failures"
        ),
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
    ],
)
def test_a_handler_or_a_failure_of_no_manifest_is_refused(
    handler: object, given: dict[str, object], reason: str
) -> None:
    """A handler, or a failure that it states, of which no manifest can be worked out is refused.

    Scenario: one fault at a time, each named by its case: the handler's form and its parameters,
    its models, its docstring, a position's mark, and the failures given beside it.

    Expected behavior:
    - each is refused as `NotAnEffect`, with the library's reason.
    """
    with pytest.raises(NotAnEffect, match=reason.replace("(", r"\(")):
        decorated(handler, **given)
