# SPDX-License-Identifier: Apache-2.0
"""The shop whose kinds the tests write, and what their files share.

Each name that a test file reads here stands in two test files or more, and is written once.
"""

import asyncio
import json
import time
from datetime import datetime
from typing import Annotated

from jobs import job
from pydantic import BaseModel, ConfigDict, Field, JsonValue
from schemas import definition, validate

from kinegraph import Example, Job, StatedFailure, Takes, effect
from kinegraph.formats.runs.calls import EffectJob

# A value that a test writes in a secret's file, invented for the tests.
INVENTED = "an-invented-key"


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


class Keyed(BaseModel):
    """What a call to the desk takes: the order, and the desk's key."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    order_id: str
    """The order."""
    key: Annotated[str, Takes.secret, Field(min_length=8)]
    """The desk's key, eight characters at least."""


class Slip(BaseModel):
    """What an order gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    slip_id: str
    """The slip's id."""


EXAMPLES = (Example(Order(order_id="o1"), Slip(slip_id="s1")),)


async def plain(job: Job, config: Order) -> Slip:
    """Order an order."""
    return Slip(slip_id=job.key + config.order_id)


# The kind of the plain handler that the workers carry.
ORDER = effect("shop.order@1", examples=EXAMPLES)(plain)

# When the work of `shop.brief@1` ended.
ENDED: list[float] = []


@effect("shop.brief@1", examples=EXAMPLES)
async def briefly(job: Job, config: Order) -> Slip:
    """End three tenths of a second after starting, and record when, in `ENDED`."""
    await asyncio.sleep(0.3)
    ENDED.append(time.monotonic())
    return Slip(slip_id=job.key + config.order_id)


@effect("shop.quit@1", examples=EXAMPLES)
async def quits(_job: Job, _config: Order) -> Slip:
    """Give up the order, as code that is cancelled from within does."""
    raise asyncio.CancelledError


# What `shop.refund@1` gives, which the tests' other kinds give too, on purpose: a kind whose
# output says nothing of its test needs none of its own. Its doc is the lock files' golden text.
class Receipt(BaseModel):
    """What a refund gives."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    refund_id: str
    """The refund's id at the payment desk."""


class Busy(StatedFailure):
    """The payment desk is closed, and opens again."""

    error_type = "shop.busy"


class Window(BaseModel):
    """When the payment desk opens again."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    opens_at: str = Field(alias="opensAt")
    """The hour at which it opens."""


class Closed(StatedFailure):
    """The payment desk is closed until it opens again."""

    error_type = "shop.closed"
    Details = Window


def decorated(handler: object, **given: object) -> None:
    """Decorates a handler, with what is given beside it.

    What is given may be of a form that the type checker refuses, as `effect` refuses it too.
    """
    keywords: dict[str, object] = {"examples": EXAMPLES, **given}
    kind = str(keywords.pop("kind", "shop.refund@1"))
    effect(kind, **keywords)(handler)  # pyright: ignore[reportArgumentType] -- refused forms


# What a node writes for its kind, and why a kind is refused that is not written so.
KIND = "as in `shop.refund@1`"


def settled(body: dict[str, JsonValue]) -> dict[str, JsonValue]:
    """Returns a body of `settle` as an attempt gives it, once it has passed its definition."""
    name = "SettleResult" if "result" in body else "SettleFailure"
    validate(body, definition("worker.v1.json", name))
    return body


class Reimbursement(BaseModel):
    """What a reimbursement takes, which takes no value of another type than its field's."""

    model_config = ConfigDict(extra="forbid", strict=True, use_attribute_docstrings=True)

    order_id: Annotated[str, Takes.expression]
    """The order to reimburse."""
    paid_at: Annotated[datetime, Takes.expression]
    """When the order was paid."""


class Reimbursed(BaseModel):
    """What a reimbursement gives."""

    model_config = ConfigDict(use_attribute_docstrings=True, serialize_by_alias=True)

    reimbursement_id: str
    """The reimbursement's id at the payment desk."""
    paid_at: datetime = Field(alias="paidAt")
    """When the order was paid."""


# The configuration of a reimbursement that a job of the handlers' tests is handed: the order, and
# when it was paid.
GIVEN: dict[str, JsonValue] = {"order_id": "o1", "paid_at": "2026-12-01T09:30:00Z"}


def handed(config: dict[str, JsonValue], *reads: tuple[str, str]) -> EffectJob:
    """Returns the second attempt at a job of the kind `shop.reimburse@1`, with its configuration.

    Each read given is a secret's name and the position in the configuration that it fills.
    """
    first = job("k1", "shop.reimburse@1", "2026-12-21T10:00:00Z", config, reads)
    return EffectJob.model_validate({**first, "attempt": 2, "node": "reimburse"})
