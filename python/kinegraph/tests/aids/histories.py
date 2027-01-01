# SPDX-License-Identifier: Apache-2.0
"""The history of a mounted process's program, as a test writes one, and what the program says.

No server is started. Temporal's own `Replayer` runs a program over a history that it is given, in
the sandbox that its library sets for every program, and refuses a program that asks for another
thing than the history holds. A test writes the history event by event (`History`), and reads each
signal that the program sends over it, in order (`said`), as an interceptor of Temporal's hears it.
Of a program that fails a task, it reads the signals up to there and the error that failed the task
(`broken`).

The program is one of the builds of `packing.py`, `Pack` where a test names none, and its work is
the one that the configuration of its argument names (`asked`).
"""

import asyncio
import re
from collections.abc import Awaitable, Callable, Sequence
from datetime import UTC, datetime, timedelta

from jobs import job
from packing import PROGRAM, Order, Pack
from pydantic import JsonValue
from temporal import argument, value
from temporalio.api.enums.v1 import EventType, SignalExternalWorkflowExecutionFailedCause
from temporalio.api.history.v1 import HistoryEvent
from temporalio.client import WorkflowHistory
from temporalio.common import RawValue
from temporalio.converter import DataConverter
from temporalio.exceptions import TimeoutError as TimedOutError
from temporalio.exceptions import TimeoutType
from temporalio.worker import (
    Interceptor,
    Replayer,
    SignalExternalWorkflowInput,
    WorkflowInboundInterceptor,
    WorkflowInterceptorClassInput,
    WorkflowOutboundInterceptor,
)
from temporalio.worker.workflow_sandbox import SandboxedWorkflowRunner, SandboxRestrictions

from kinegraph.sdk.temporal.mounted import Mounted

# The key of the job that the program is started for, and the id of its run's program.
KEY = '["r1",["restock",[]]]'
RUN = "shop/r1"

# What a program asks for in a task of Temporal's, as the history holds it.
SAYS = EventType.EVENT_TYPE_SIGNAL_EXTERNAL_WORKFLOW_EXECUTION_INITIATED
WAITS = EventType.EVENT_TYPE_TIMER_STARTED
WAITS_NO_MORE = EventType.EVENT_TYPE_TIMER_CANCELED
ASKS = EventType.EVENT_TYPE_ACTIVITY_TASK_SCHEDULED
ASKS_NO_MORE = EventType.EVENT_TYPE_ACTIVITY_TASK_CANCEL_REQUESTED
ENDS = EventType.EVENT_TYPE_WORKFLOW_EXECUTION_COMPLETED
ENDS_CANCELLED = EventType.EVENT_TYPE_WORKFLOW_EXECUTION_CANCELED
FAILS = EventType.EVENT_TYPE_WORKFLOW_EXECUTION_FAILED

# Why Temporal refuses a signal to a program that has ended, or that it never had.
NOT_FOUND = SignalExternalWorkflowExecutionFailedCause.Value(
    "SIGNAL_EXTERNAL_WORKFLOW_EXECUTION_FAILED_CAUSE_EXTERNAL_WORKFLOW_EXECUTION_NOT_FOUND"
)

# What Temporal's library says of the error that failed a program's task: first the error's message,
# and last, after what it says of each cause, the error's type.
FAULT = re.compile(r'message: "((?:[^"\\]|\\.)*)".*r#type: "([^"]*)"', re.DOTALL)

# A signal as a program sends it: its name, the program that it goes to, and the JSON value that it
# carries.
Said = tuple[str, str, JsonValue]


# A work of `packing.py`, which the program does where its configuration names it.
Work = Callable[[Mounted, Order], Awaitable[None]]


def asked(work: Work, **given: JsonValue) -> RawValue:
    """Returns the argument that the runner starts a program with, for the work given.

    `given` is what the argument holds in place of what it holds for an order.
    """
    config: JsonValue = {"order_id": "o1", "due": "2027-01-01T10:00:00Z", "work": work.__name__}
    handed = job(KEY, PROGRAM, "", {})
    handed |= {"node": "restock", "tag": "[]", "given": {"config": config}, **given}
    del handed["attempt"]
    return argument(handed)


class History:
    """The history of one program, which opens with its start.

    Each method writes what one thing leaves in the history, and returns the history, so that a
    test's history reads as what happened, in order.
    """

    def __init__(self, given: RawValue, *, continued: str = "") -> None:
        """Opens the history with the argument given, of a program that continued another's run."""
        self.events: list[HistoryEvent] = []
        start = self._event(EventType.EVENT_TYPE_WORKFLOW_EXECUTION_STARTED)
        started = start.workflow_execution_started_event_attributes
        started.workflow_type.name = PROGRAM
        started.task_queue.name = "shop"
        started.original_execution_run_id = "execution-1"
        started.continued_execution_run_id = continued
        started.workflow_task_timeout.FromSeconds(10)
        # A parent that is not the run's program: what a program says goes to neither it nor another
        # that Temporal names, but to the one that the argument names.
        started.parent_workflow_namespace = "default"
        started.parent_workflow_execution.workflow_id = "shop/r0"
        started.parent_workflow_execution.run_id = "execution-p"
        started.input.payloads.append(given.payload)

    def task(self, *asked: EventType.ValueType) -> "History":
        """A task of Temporal's in which the program runs, and asks for what is given, in order."""
        started = len(self.begins().events)
        ended = self._event(EventType.EVENT_TYPE_WORKFLOW_TASK_COMPLETED)
        ended.workflow_task_completed_event_attributes.scheduled_event_id = started - 1
        ended.workflow_task_completed_event_attributes.started_event_id = started
        for each in asked:
            self._event(each)
        return self

    def begins(self) -> "History":
        """A task of Temporal's that has not ended: the program runs in it for the first time."""
        self._event(EventType.EVENT_TYPE_WORKFLOW_TASK_SCHEDULED)
        scheduled = len(self.events)
        started = self._event(EventType.EVENT_TYPE_WORKFLOW_TASK_STARTED)
        started.workflow_task_started_event_attributes.scheduled_event_id = scheduled
        return self

    def says(self, times: int) -> "History":
        """The program sends as many signals, one in a task, and Temporal says that it has each."""
        for _ in range(times):
            self.task(SAYS).heard()
        return self

    def heard(self) -> "History":
        """Temporal says that it has the signal that the program sent last."""
        said = self._last(SAYS)
        event = self._event(EventType.EVENT_TYPE_EXTERNAL_WORKFLOW_EXECUTION_SIGNALED)
        event.external_workflow_execution_signaled_event_attributes.initiated_event_id = said
        return self

    def refused(self) -> "History":
        """Temporal says that there is no program to take the signal that was sent last."""
        said = self._last(SAYS)
        event = self._event(EventType.EVENT_TYPE_SIGNAL_EXTERNAL_WORKFLOW_EXECUTION_FAILED)
        failed = event.signal_external_workflow_execution_failed_event_attributes
        failed.initiated_event_id = said
        failed.cause = NOT_FOUND
        return self

    def fails(self, error: Exception) -> "History":
        """The activity that was asked for last fails, with the error that its code raised."""
        return self._lost(EventType.EVENT_TYPE_ACTIVITY_TASK_FAILED, error)

    def times_out(self) -> "History":
        """The activity that the program asked for last takes longer than it may."""
        error = TimedOutError(
            "too slow", type=TimeoutType.START_TO_CLOSE, last_heartbeat_details=[]
        )
        return self._lost(EventType.EVENT_TYPE_ACTIVITY_TASK_TIMED_OUT, error)

    def rings(self) -> "History":
        """The time of the timer that the program waits for has come."""
        event = self._event(EventType.EVENT_TYPE_TIMER_FIRED)
        fired = event.timer_fired_event_attributes
        fired.timer_id, fired.started_event_id = "1", self._last(WAITS)
        return self

    def cancelled(self) -> "History":
        """Somebody asks Temporal to cancel the program."""
        self._event(EventType.EVENT_TYPE_WORKFLOW_EXECUTION_CANCEL_REQUESTED)
        return self

    def _lost(self, kind: EventType.ValueType, error: Exception) -> "History":
        """Writes that the last activity began and was lost, with the error as Temporal has it."""
        asked = self._last(ASKS)
        begun = self._event(EventType.EVENT_TYPE_ACTIVITY_TASK_STARTED)
        begun.activity_task_started_event_attributes.scheduled_event_id = asked
        event = self._event(kind)
        name = event.WhichOneof("attributes")
        assert name is not None
        lost = getattr(event, name)
        lost.scheduled_event_id, lost.started_event_id = asked, begun.event_id
        values = DataConverter.default
        values.failure_converter.to_failure(error, values.payload_converter, lost.failure)
        return self

    def _last(self, kind: EventType.ValueType) -> int:
        """Returns the id of the last event of a type."""
        return max(event.event_id for event in self.events if event.event_type == kind)

    def _event(self, kind: EventType.ValueType) -> HistoryEvent:
        """Writes an event of a type, a second after the one before, with what it has to hold."""
        event = HistoryEvent(event_id=len(self.events) + 1, event_type=kind)
        event.event_time.FromDatetime(
            datetime(2027, 1, 1, tzinfo=UTC) + timedelta(seconds=len(self.events))
        )
        name = EventType.Name(kind).removeprefix("EVENT_TYPE_").lower()
        held = getattr(event, f"{name}_event_attributes")
        held.SetInParent()
        if kind in {WAITS, WAITS_NO_MORE}:
            held.timer_id = "1"
        elif kind == ASKS:
            held.activity_id = "1"
            held.activity_type.name = "weigh"
        elif kind == ASKS_NO_MORE:
            held.scheduled_event_id = self._last(ASKS)
        self.events.append(event)
        return event


class _Hearing(Interceptor):
    """What hears each signal that a program sends, before Temporal's library sends it."""

    def __init__(self, heard: list[Said], *, breaks_on: str = "") -> None:
        """Holds where each signal is written, and the name of one that it breaks on, if it does."""
        self._heard = heard
        self._breaks_on = breaks_on

    def workflow_interceptor_class(
        self,
        input: WorkflowInterceptorClassInput,  # noqa: A002, ARG002 -- as Temporal's library names it
    ) -> type[WorkflowInboundInterceptor]:
        """Returns what Temporal's library makes for each program."""
        written, breaks_on = self._heard, self._breaks_on

        class Outbound(WorkflowOutboundInterceptor):
            async def signal_external_workflow(
                self,
                input: SignalExternalWorkflowInput,  # noqa: A002 -- as Temporal's library names it
            ) -> None:
                if input.signal == breaks_on:
                    raise LookupError(breaks_on)
                [carried] = input.args
                assert isinstance(carried, RawValue)
                written.append((input.signal, input.workflow_id, value(carried)))
                await super().signal_external_workflow(input)

        class Inbound(WorkflowInboundInterceptor):
            def init(self, outbound: WorkflowOutboundInterceptor) -> None:
                super().init(Outbound(outbound))

        return Inbound


def said(
    history: History,
    converter: DataConverter = DataConverter.default,
    *,
    passing: Sequence[str] = (),
    failing: Sequence[type[Exception]] = (),
    build: type = Pack,
) -> list[Said]:
    """Returns each signal that the program sends over a history, in order.

    `converter` is the converter of values of the program's worker, `passing` lists the modules that
    its runner passes through the sandbox, and `failing` the types of error that the worker names as
    failures. `build` is the program that is run, one of `packing.py`. It raises Temporal's own
    error where the program asks for another thing than the history holds, or fails a task that the
    history holds as one that ended.
    """
    heard: list[Said] = []
    replayer = Replayer(
        workflows=[build],
        interceptors=[_Hearing(heard)],
        data_converter=converter,
        workflow_runner=SandboxedWorkflowRunner(
            restrictions=SandboxRestrictions.default.with_passthrough_modules(*passing)
        ),
        workflow_failure_exception_types=failing,
    )
    failure = asyncio.run(_told(replayer, history))
    if failure is not None:
        raise failure
    return heard


def broken(history: History, *, breaks_on: str = "") -> tuple[list[Said], str]:
    """Returns each signal that the program sends before it fails its task, and the error of that.

    The error is the one that the program raised, its type and its message, as Temporal's library
    was given it. The history holds the task as one that ended, since the library says nothing of
    one that has only begun. `breaks_on` names a signal that an interceptor of the program's worker
    breaks on, as an author's own may. A program that fails no task, or that asks for another thing
    than the history holds, is refused.
    """
    heard: list[Said] = []
    replayer = Replayer(workflows=[Pack], interceptors=[_Hearing(heard, breaks_on=breaks_on)])
    failure = asyncio.run(_told(replayer, history))
    # A program that asks for another thing is told by an error of another class.
    assert isinstance(failure, RuntimeError), f"no task of the program's failed: {failure}"
    found = FAULT.search(str(failure))
    assert found is not None, failure
    message, name = found.groups()
    return heard, f"{name}: {message}"


async def _told(replayer: Replayer, history: History) -> Exception | None:
    """Runs a program over a history, and returns Temporal's error where its library refuses it."""
    ran = WorkflowHistory(f"{RUN}/k1", history.events)
    return (await replayer.replay_workflow(ran, raise_on_replay_failure=False)).replay_failure


def emission(number: int, payload: JsonValue) -> Said:
    """Returns the signal that says the emission of a number in the program, on `packed`."""
    carried: JsonValue = {
        "job": KEY,
        "id": f'[["r1",["restock",[]]],{number}]',
        "port": "packed",
        "payload": payload,
    }
    return ("kinegraph.emission", RUN, carried)


def ended(**failure: JsonValue) -> Said:
    """Returns the signal that says that the program ended: with nothing, or with a failure."""
    carried: dict[str, JsonValue] = {"job": KEY}
    return ("kinegraph.ended", RUN, {**carried, "failure": failure} if failure else carried)


def crashed(message: str) -> Said:
    """Returns the signal that says that the program ended in a crash, with its message."""
    return ended(type="attempt.crashed", message=message, retryable=True)
