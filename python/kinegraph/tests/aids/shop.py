# SPDX-License-Identifier: Apache-2.0
"""The shop whose kinds the handlers' and the worker's tests write, and what their files share.

Each name that a test file reads here stands in two test files or more, and is written once.
"""

import json
from datetime import datetime
from typing import Annotated

from pydantic import BaseModel, ConfigDict, JsonValue
from schemas import definition, validate

from kinegraph import Example, Job, StatedFailure, Takes, effect
from kinegraph.runs.calls import EffectJob, SettleFailure, SettleResult


def same(written: object, expected: object) -> bool:
    """Returns whether two values are one JSON value, each number and each boolean of its type.

    The standard library writes `500` and `500.0`, `true` and `1`, and `-0.0` and `0` apart.
    """
    return json.dumps(written, sort_keys=True) == json.dumps(expected, sort_keys=True)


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


async def plain(job: Job, config: Order) -> Slip:
    """Order an order."""
    return Slip(slip_id=job.key + config.order_id)


class Receipt(BaseModel):
    """What a refund gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    refund_id: str
    """The refund's id at the payment desk."""


class Busy(StatedFailure):
    """The payment desk is closed, and opens again."""

    error_type = "shop.busy"


def decorated(handler: object, **given: object) -> None:
    """Decorates a handler, with what is given beside it.

    What is given may be of a form that the type checker refuses, as `effect` refuses it too.
    """
    keywords: dict[str, object] = {"examples": EXAMPLES, **given}
    kind = str(keywords.pop("kind", "shop.refund@1"))
    effect(kind, **keywords)(handler)  # pyright: ignore[reportArgumentType] -- refused forms


# What a node writes for its kind, and why a kind is refused that is not written so.
KIND = "as in `shop.refund@1`"


def settled(body: SettleResult | SettleFailure) -> dict[str, JsonValue]:
    """Returns a body of `settle` as a worker writes it, once it has passed its definition."""
    written = json.loads(body.written())
    name = "SettleResult" if isinstance(body, SettleResult) else "SettleFailure"
    validate(written, definition("worker.v1.json", name))
    return written


class Refund(BaseModel):
    """What a refund takes, which takes no value of another type than its field's."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    order_id: Annotated[str, Takes.expression]
    """The order to refund."""
    at: Annotated[datetime, Takes.expression]
    """When the order was paid."""


# The configuration of a refund that a job of the handlers' tests is handed: the order, and when
# it was paid.
GIVEN: dict[str, JsonValue] = {"order_id": "o1", "at": "2026-12-01T09:30:00Z"}


def handed(config: dict[str, JsonValue]) -> EffectJob:
    """Returns the second attempt at a job of the kind `shop.refund@1`, with its configuration."""
    return EffectJob.model_validate(
        {
            "key": "k1",
            "attempt": 2,
            "kind": "shop.refund",
            "version": "1",
            "run": "r1",
            "node": "refund",
            "tag": "t1",
            "space": "shop",
            "given": {"config": config},
            "secrets": [],
            "deadline": "2026-12-21T10:00:00Z",
            "trace": f"00-{'1' * 32}-{'2' * 16}-01",
        }
    )
