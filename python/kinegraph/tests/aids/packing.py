# SPDX-License-Identifier: Apache-2.0
"""The program of a mounted process that the tests run, `shop.pack@1`, and the works that it does.

It is written as an author writes one (temporal §6). The sandbox of Temporal's library imports this
file again for each program, and passes `shop.py` through alone, as an author has it pass what the
program shares with the activities. Its configuration names the work that it does, a function of
this file, so that what a work is given and what it meets is seen in what it emits.
"""

import asyncio
import math
from contextlib import suppress
from datetime import datetime, timedelta

from pydantic import BaseModel, ConfigDict, Field, JsonValue, field_validator
from stated import Busy, Nameless, Window
from temporalio import workflow
from temporalio.common import RawValue
from temporalio.exceptions import ActivityError, ApplicationError, CancelledError

from kinegraph.sdk.temporal.mounted import Mounted, mounted

with workflow.unsafe.imports_passed_through():
    import shop

# The type of the program, which is the kind as a node writes it.
PROGRAM = "shop.pack@1"

# Values that JSON's canonical form writes otherwise than Python does: a whole number with a
# fraction, one that is large and one that is small, one past what a float holds, keys out of
# order, and texts of more than ASCII.
VALUES: dict[str, JsonValue] = {
    "whole": 3.0,
    "large": 1e21,
    "small": 1e-7,
    "past": 2**63 + 1,
    "b": "a cost of 3 €\u2028",
    "a": ["\U0001f4e6", "\x7f", "</", None, True],
}


class Order(BaseModel):
    """What packing an order takes: the order, when it is due, and the work that the test asks."""

    model_config = ConfigDict(extra="forbid", strict=True)

    order_id: str
    due: datetime
    work: str

    @field_validator("work")
    @classmethod
    def known(cls, work: str) -> str:
        """Looks the work up among those of this file, and lets Python's own error go."""
        return WORKS[work].__name__


class Packed(BaseModel):
    """What packing an order emits."""

    box_count: int = Field(alias="boxCount")


class Reply(BaseModel):
    """What another desk answered, as it stands."""

    reply: JsonValue


# What a failure of the packing desk says.
BUSY = "The desk is busy."

# What a failure of the payment desk says.
CLOSED = "The payment desk is closed."

# A text that UTF-8 does not write, as `json.loads` gives one of the text `"\udc80"`.
GARBLED = "s\udc80"

# What an error that no work states says.
LOST = "no such order"


class HaltError(BaseException):
    """An author's own exception, which is no `Exception`."""


async def packs(job: Mounted, _order: Order) -> None:
    """Emits a model, one field of which has another name in JSON."""
    await job.emit("packed", Packed(boxCount=3))


async def tells(job: Mounted, order: Order) -> None:
    """Emits what it was handed."""
    read: JsonValue = {"order_id": order.order_id, "year": order.due.year}
    await job.emit("packed", {"key": job.key, "trace": job.trace, "order": read})


async def places(job: Mounted, _order: Order) -> None:
    """Emits whose work it does: the space, the run and the node that it was handed."""
    await job.emit("packed", {"space": job.space, "run": job.run, "node": job.node})


async def once(job: Mounted, _order: Order) -> None:
    """Emits one thing."""
    await job.emit("packed", 1)


async def repeats(job: Mounted, order: Order) -> None:
    """Emits its configuration, a model that holds an instant."""
    await job.emit("packed", order)


async def twice(job: Mounted, _order: Order) -> None:
    """Emits two things, one after the other."""
    await job.emit("packed", 1)
    await job.emit("packed", 2)


async def at_once(job: Mounted, _order: Order) -> None:
    """Emits two things at once."""
    await asyncio.gather(job.emit("packed", 1), job.emit("packed", 2))


async def writes(job: Mounted, _order: Order) -> None:
    """Emits the values that the canonical form writes otherwise than Python does."""
    await job.emit("packed", VALUES)


async def spoils(job: Mounted, _order: Order) -> None:
    """Emits what is no JSON value, a number and a text, and then a thing that is one."""
    refused: list[JsonValue] = []
    for spoilt in (math.inf, GARBLED):
        try:
            await job.emit("packed", {"weight": spoilt})
        except ValueError as error:
            refused.append(type(error).__name__)
    await job.emit("packed", refused)


async def persists(job: Mounted, _order: Order) -> None:
    """Emits what Temporal refuses, and then why."""
    try:
        await job.emit("packed", 1)
    except ApplicationError as refused:
        await job.emit("packed", refused.message)


async def busy(_job: Mounted, _order: Order) -> None:
    """Ends in a failure that the kind states."""
    details = Window(opensAt="9")
    raise Busy(BUSY, retryable=False, details=details, retry_after_seconds=2.5)


async def closed(_job: Mounted, _order: Order) -> None:
    """Ends in a failure whose class the program passes through the sandbox."""
    details = shop.Window(opensAt="9")
    raise shop.Closed(CLOSED, retryable=False, details=details, retry_after_seconds=2.5)


async def garbles(_job: Mounted, _order: Order) -> None:
    """Ends in a failure whose message UTF-8 does not write."""
    raise Busy(GARBLED, retryable=False)


async def quotes(_job: Mounted, _order: Order) -> None:
    """Ends in a failure whose details hold a text that UTF-8 does not write."""
    raise Busy(BUSY, retryable=False, details=Reply(reply=GARBLED))


async def misstates(_job: Mounted, _order: Order) -> None:
    """Ends in a failure of a wait that no failure holds."""
    raise Busy(BUSY, retryable=True, retry_after_seconds=-1)


async def misnames(_job: Mounted, _order: Order) -> None:
    """Ends in a failure whose class names no error type."""
    raise Nameless(BUSY, retryable=True)


async def breaks(job: Mounted, _order: Order) -> None:
    """Emits, and ends in an error that it does not state."""
    await job.emit("packed", 1)
    raise LookupError(LOST)


async def joins(job: Mounted, _order: Order) -> None:
    """Emits, and ends in a group that holds an error of Temporal's, as a group of tasks does."""
    await job.emit("packed", 1)
    group = "what the tasks met"
    raise ExceptionGroup(group, [ApplicationError(LOST)])


async def busy_in_a_group(job: Mounted, _order: Order) -> None:
    """Emits, and ends in a group that holds a failure that it states."""
    await job.emit("packed", 1)
    group = "what the tasks met"
    raise ExceptionGroup(group, [Busy(BUSY, retryable=True)])


async def halts(_job: Mounted, _order: Order) -> None:
    """Ends in an exception that is no `Exception`."""
    raise HaltError(LOST)


async def waits(_job: Mounted, _order: Order) -> None:
    """Waits for an hour."""
    await asyncio.sleep(3600)


async def waits_in_a_group(job: Mounted, order: Order) -> None:
    """Waits for an hour, and where it is cancelled raises the cancel in a group."""
    try:
        await waits(job, order)
    except asyncio.CancelledError as cancel:
        group = "what the tasks met"
        raise BaseExceptionGroup(group, [cancel]) from None


async def overruns(_job: Mounted, _order: Order) -> None:
    """Waits for what never comes, for an hour at most, and ends in the limit that passed."""
    await workflow.wait_condition(lambda: False, timeout=timedelta(hours=1))


async def asks(_job: Mounted, _order: Order) -> None:
    """Waits for an activity."""
    await workflow.execute_activity("weigh", start_to_close_timeout=timedelta(hours=1))


def tasks() -> asyncio.TaskGroup:
    """Returns a group of tasks, past the sandbox's warning of the order in which it cancels them.

    Each work here puts one task in its group, so there is one order.
    """
    with workflow.unsafe.sandbox_unrestricted():
        return asyncio.TaskGroup()


async def asks_in_a_group(job: Mounted, order: Order) -> None:
    """Waits for an activity in a group of tasks."""
    async with tasks() as group:
        group.create_task(asks(job, order))


async def asks_in_a_nested_group(job: Mounted, order: Order) -> None:
    """Waits for an activity in a group of tasks that is itself a task of a group."""
    async with tasks() as group:
        group.create_task(asks_in_a_group(job, order))


async def unwraps(job: Mounted, order: Order) -> None:
    """Waits for an activity, and ends in the error of its code, raised from what held it."""
    try:
        await asks(job, order)
    except ActivityError as error:
        if error.cause is None:
            raise
        raise error.cause from error


async def yields(_job: Mounted, _order: Order) -> None:
    """Waits for an hour, and returns where it is cancelled."""
    try:
        await asyncio.sleep(3600)
    except asyncio.CancelledError:
        return


async def falls(_job: Mounted, _order: Order) -> None:
    """Waits for an hour, and where it is cancelled ends in an error that it does not state."""
    try:
        await asyncio.sleep(3600)
    except asyncio.CancelledError:
        raise LookupError(LOST) from None


async def falls_in_a_group(job: Mounted, order: Order) -> None:
    """Waits for an hour beside an activity, and ends in an error where the two are cancelled."""
    async with tasks() as group:
        group.create_task(asks(job, order))
        await falls(job, order)


async def takes(job: Mounted, order: Order) -> None:
    """Waits as `falls_in_a_group` does, and returns where the two are cancelled."""
    with suppress(ExceptionGroup):
        await falls_in_a_group(job, order)


async def counts(job: Mounted, _order: Order) -> None:
    """Emits, and where it is cancelled emits twice more, before it lets the cancel go on."""
    try:
        await job.emit("packed", 1)
    except asyncio.CancelledError:
        await job.emit("packed", "cancelled")
        await job.emit("packed", "once")
        raise


async def gives_up(_job: Mounted, _order: Order) -> None:
    """Ends as cancelled code ends, which nobody asked."""
    raise asyncio.CancelledError


async def gives_up_in_a_group(job: Mounted, _order: Order) -> None:
    """Emits, and ends in a group that holds a cancel of Temporal's alone, which nobody asked."""
    await job.emit("packed", 1)
    group = "what the tasks met"
    raise ExceptionGroup(group, [CancelledError()])


async def continues(_job: Mounted, _order: Order) -> None:
    """Continues as new."""
    workflow.continue_as_new("another argument")


async def continues_in_a_group(_job: Mounted, _order: Order) -> None:
    """Continues as new, and raises that in a group, as a group of tasks raises what it met."""
    try:
        workflow.continue_as_new("another argument")
    except workflow.ContinueAsNewError as again:
        group = "what the tasks met"
        raise BaseExceptionGroup(group, [again]) from None


async def sends_off(job: Mounted, _order: Order) -> None:
    """Returns, with an emission of its own on its way."""
    LEFT.append(asyncio.create_task(job.emit("packed", 1)))


async def leaves(job: Mounted, _order: Order) -> None:
    """Returns, with a task of its own left that then emits."""

    async def late() -> None:
        await asyncio.sleep(0)
        await job.emit("packed", "late")

    LEFT.append(asyncio.create_task(late()))


# The tasks that a work left, which would be dropped with nothing that holds them.
LEFT: list[asyncio.Task[None]] = []


WORKS = {
    work.__name__: work
    for work in (
        packs,
        tells,
        places,
        once,
        repeats,
        twice,
        at_once,
        writes,
        spoils,
        persists,
        busy,
        closed,
        garbles,
        quotes,
        misstates,
        misnames,
        breaks,
        joins,
        busy_in_a_group,
        halts,
        waits,
        waits_in_a_group,
        overruns,
        asks,
        asks_in_a_group,
        asks_in_a_nested_group,
        unwraps,
        yields,
        falls,
        falls_in_a_group,
        counts,
        gives_up,
        gives_up_in_a_group,
        continues,
        continues_in_a_group,
        sends_off,
        leaves,
    )
}


@workflow.defn(name=PROGRAM)
class Pack:
    """The program: it does the work that its configuration names."""

    @workflow.run
    async def run(self, argument: RawValue) -> None:
        """Does the work of the mounted process."""
        await mounted(argument, Order, self.pack)

    async def pack(self, job: Mounted, order: Order) -> None:
        """Packs an order."""
        await WORKS[order.work](job, order)


# What the program's next build does in place of each work that has a fault, for the same argument.
MENDED = {
    breaks.__name__: once,
    joins.__name__: once,
    busy_in_a_group.__name__: once,
    gives_up_in_a_group.__name__: once,
    falls.__name__: yields,
    falls_in_a_group.__name__: takes,
}


@workflow.defn(name=PROGRAM)
class Mended:
    """The program as its next build has it, whose works have no fault."""

    @workflow.run
    async def run(self, argument: RawValue) -> None:
        """Does the work of the mounted process."""
        await mounted(argument, Order, self.pack)

    async def pack(self, job: Mounted, order: Order) -> None:
        """Packs an order, without the fault."""
        await MENDED[order.work](job, order)


@workflow.defn(name=PROGRAM, failure_exception_types=[LookupError])
class Naming:
    """The program, whose definition names `LookupError` to Temporal's library as a failure."""

    @workflow.run
    async def run(self, argument: RawValue) -> None:
        """Does the work of the mounted process."""
        await mounted(argument, Order, self.pack)

    async def pack(self, job: Mounted, order: Order) -> None:
        """Packs an order."""
        await WORKS[order.work](job, order)
