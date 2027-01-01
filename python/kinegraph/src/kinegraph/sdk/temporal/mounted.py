# SPDX-License-Identifier: Apache-2.0
"""The work of a mounted process, as its author writes it in a program of Temporal's (temporal §6).

The Temporal runner starts one program for each firing of a kind that is mounted, with one argument.
The author's program hands `mounted` that argument, the model of the kind's configuration and the
work, and says nothing to the run by itself:

    @workflow.defn(name="shop.pack@1")
    class Pack:
        @workflow.run
        async def run(self, argument: RawValue) -> None:
            await mounted(argument, Order, self.pack)

        async def pack(self, job: Mounted, order: Order) -> None:
            boxes = await workflow.execute_activity(...)
            await job.emit("packed", Packed(boxes=boxes))

The program speaks to the run's program by two signals: `kinegraph.emission`, for each thing that
the work emits, and `kinegraph.ended`, its last word.

Laws:
- a signal goes to the program whose id is made of the argument's `space` and `run`, and one goes
  only once Temporal has answered the one before, so that the run is handed them in the order in
  which the program made them;
- an emission's id is made of the job's key and the emission's number in the program, from 1, and is
  written as the machine writes a key of parts (machine §4), so a program that is carried on from
  its history makes the same ids again;
- `kinegraph.ended` is said once, however the work ends, and nothing is said after it: with nothing
  where the work returned, and otherwise with the failure that `Effect.attempt` gives for the same
  error, or with `attempt.crashed` where the program was cancelled, or where the work ended in an
  exception that is no `Exception`. A `KeyboardInterrupt` and a `SystemExit`, with which Python
  stops a process, are no end of the work, and are let go;
- an `Exception` that the work did not state, that is not the cancel that was asked of the program,
  and that Temporal's library does not take for a failure (`workflow.is_failure_exception`), is a
  fault of the code and no end of the work. It is raised as it came, and no word is said: Temporal
  fails the program's task and hands it out again, so a build without the fault goes on from where
  the program stood;
- a `StatedFailure` is known by the name of the class, since there may be two: the class of a
  failure that the author has passed through the sandbox derives from the worker's own
  `StatedFailure`, which is another object than the one that the program imports;
- a crash in an error of Temporal's library says each cause that the library holds of it too, since
  the error's own text says little, as "Activity task failed" does;
- a cancel that comes while an emission waits for Temporal's answer is raised once the answer is
  there: Temporal's library would take the cancel as the signal's own, and the work would not hear
  of it. One that comes while the last word waits is not raised, since the work has ended by then;
- a program whose work ended with the cancel that was asked of it ends as cancelled, and so does one
  that was asked to cancel and whose work ended in a group that holds nothing but cancels, as
  `asyncio.TaskGroup` raises of an activity that was cancelled in it; one whose argument is not read
  fails; and every other that ends does so with nothing, which nobody reads;
- it carries no program that continues as new, since the numbers of the program's emissions would
  begin again at 1, and the run would take them as duplicates: a work that asks for it, and a
  program that did, has failed with `attempt.crashed`;
- it finds no secret's value, since what a program is given stands in Temporal's history: where the
  configuration reads a secret the work is not run, and has failed with `secret.not_found`;
- each value crosses as one JSON text in plain JSON, whatever payload converter the program's
  worker has. The worker has no payload codec, since the run's program reads one plain JSON text
  (temporal §10).

It runs in the sandbox of Temporal's library as that library sets it, which imports this module
again for each program, and the rest of the package that this module reads.
"""

import asyncio
import json
import logging
from collections.abc import Awaitable, Callable
from dataclasses import dataclass, field
from typing import TypeGuard, TypeVar

from pydantic import BaseModel, JsonValue, ValidationError
from temporalio import workflow
from temporalio.api.common.v1 import Payload
from temporalio.common import RawValue
from temporalio.exceptions import (
    ApplicationError,
    FailureError,
    TemporalError,
    is_cancelled_exception,
)

from kinegraph.formats.model import Model
from kinegraph.formats.runs.calls import (
    EffectGiven,
    Failure,
    SecretNotFound,
    SecretRead,
    SecretWhat,
)
from kinegraph.sdk.carried import named
from kinegraph.sdk.handlers import Job, StatedFailure, crash, failure_of, given_violated, said
from kinegraph.sdk.temporal.activity import PLAIN_JSON

# What is said of a last word that Temporal refuses. The logger that Temporal's library gives a
# program would add the program's type and its id to the line, which security §4 keeps out of it.
_LOG = logging.getLogger(__name__)

ConfigT = TypeVar("ConfigT", bound=BaseModel)

# Why a program whose argument is not read fails, which holds nothing of the argument.
_UNREAD = (
    "the program's argument is no job of a mounted process: the Temporal runner starts the "
    "program, with one JSON object in plain JSON (temporal §6)"
)

# What is said of a program that continues as new, and what its author does.
_CONTINUED = (
    "The program called `continue_as_new`, and the numbers of its emissions would begin again at "
    "1: keep the work of a mounted process within one execution of its program."
)

# What is said of a program that was cancelled.
_CANCELLED = "The program was cancelled, and the kind's code ended with it."


class _Argument(Model):
    """What the library reads of a program's one argument, each field as a worker is handed it."""

    key: str
    space: str
    kind: str
    version: str
    run: str
    node: str
    tag: str
    given: EffectGiven
    secrets: list[SecretRead]
    trace: str


class _Emission(Model):
    """What `kinegraph.emission` carries."""

    job: str
    id: str
    port: str
    payload: JsonValue


class _Ended(Model):
    """What `kinegraph.ended` carries."""

    job: str
    failure: Failure | None = None


class _Line:
    """What a program says to the run's program, one signal after another."""

    def __init__(self, asked: _Argument) -> None:
        """Holds the job that the program was started for, and finds the run's program."""
        self._asked = asked
        self._to = workflow.get_external_workflow_handle(f"{asked.space}/{asked.run}")
        self._turn = asyncio.Lock()
        self._emitted = 0

    async def emission(self, port: str, payload: JsonValue) -> None:
        """Says an emission, and returns once Temporal has it.

        One that cannot be written is not said, and its number is the next one's.
        """
        async with self._turn:
            number = self._emitted + 1
            # The job's key is the list of its parts, and stands as that list in the id.
            key = self._asked.key
            emission = _Emission(job=key, id=f"[{key},{number}]", port=port, payload=payload)
            written = emission.written()
            self._emitted = number
            sent = asyncio.create_task(self._signal("kinegraph.emission", written))
            cancelled = await _done(sent)
            refused = sent.exception()
            # Where both came, the work hears the cancel, and nothing of what Temporal refused.
            error = refused if cancelled is None else cancelled
            if error is not None:
                raise error

    async def ended(self, failure: Failure | None) -> None:
        """Says that the program ended, and returns once Temporal has answered.

        The turn stays taken. A failure that cannot be written, such as one of a text that UTF-8
        does not write, is said as a crash. Where Temporal refuses the word, the log says so.
        """
        await self._turn.acquire()
        try:
            written = _Ended(job=self._asked.key, failure=failure).written()
        except ValueError as error:
            written = _Ended(job=self._asked.key, failure=crash(said(error))).written()
        try:
            await self._signal("kinegraph.ended", written)
        except FailureError:
            # The run has ended, and its program with it: what is said of the work changes nothing.
            # A program that is carried on from its history has said so already.
            if not workflow.unsafe.is_replaying():
                _LOG.warning(
                    "Temporal refused the word that the work of the attempt at %s ended: the run "
                    "does not hear it",
                    named(self._asked),
                )

    async def _signal(self, name: str, written: str) -> None:
        """Sends a signal, and returns once Temporal has it."""
        payload = Payload(metadata={"encoding": PLAIN_JSON}, data=written.encode())
        await self._to.signal(name, RawValue(payload))


@dataclass(frozen=True, kw_only=True)
class Mounted(Job):
    """The job of a mounted process, which its work is handed: a `Job` with which it emits."""

    space: str
    """The run's space, by which the work of a program that serves several spaces knows whose it
    is."""
    run: str
    """The run's id, by which the author's own records and log lines name the run."""
    node: str
    """The id of the run's node that the work is for, which tells two nodes of one kind apart."""
    _line: _Line = field(repr=False)

    async def emit(self, port: str, payload: BaseModel | JsonValue) -> None:
        """Emits a payload on a port of the kind, and returns once Temporal has the emission.

        The payload is a model, which is written as an effect's result is, or a JSON value. The
        engine holds the port and the payload to the kind's manifest as the emission arrives, and
        nothing here does. An emission waits for those before it, and a cancel that comes once it
        is on its way is raised when Temporal has answered.

        Raises:
            ValueError: Where the payload is no JSON value, such as `inf`, or a text that UTF-8 does
                not write. Nothing is sent.
            FailureError: Where Temporal refuses the emission, as it does once the run has ended:
                nobody hears the program any more.

        """
        if isinstance(payload, BaseModel):
            payload = payload.model_dump(mode="json", by_alias=True)
        await self._line.emission(port, payload)


async def mounted(
    argument: RawValue,
    config: type[ConfigT],
    work: Callable[[Mounted, ConfigT], Awaitable[object]],
) -> None:
    """Does the work of a mounted process, and tells the run that it ended, however it ends.

    The program's `run` awaits it, and does nothing else. `argument` is what the runner started the
    program with, `config` is the model of the kind's configuration, and `work` is handed the job
    and the configuration. What the work returns is read by nobody. The program's worker may have
    any payload converter, and has no payload codec: the run's program reads one plain JSON text
    (temporal §10).

    A `StatedFailure` that the work raises is the attempt's failure. An error that Temporal's
    library takes for a failure fails the attempt with `attempt.crashed`: one of Temporal's own,
    such as an activity's, a time limit that passed (`asyncio.TimeoutError`), and one of a type that
    the author names to that library, for the program in `failure_exception_types` or for its worker
    in `workflow_failure_exception_types`. Any other `Exception` is a fault of the code, such as a
    `KeyError`, or an `ExceptionGroup`, even one that holds a `StatedFailure`: no run is told, and
    the program does not end. Temporal hands its task out again, and a build without the fault goes
    on from where the program stood. Until then the job's deadline counts. Where the program was
    cancelled, a group that holds nothing but cancels is the cancel, and no fault.

    What the program does outside `mounted` is not told to the run. Where a handler of a signal,
    which the author adds to the program, raises an error of Temporal's library, such as an
    `ApplicationError`, Temporal fails the program, and no last word is said. Where the handler of
    an update does, the update alone fails, and the work goes on.

    Raises:
        ApplicationError: Where the argument is no job of a mounted process: no run is told, the
            program fails, and the run that started it learns of it at the job's deadline.
        CancelledError: Where the program was cancelled and the work ended with it, or the error
            of Temporal's that holds it, as the work raised it; and an `asyncio.CancelledError` in
            the place of a group of cancels, which Temporal's library does not take for one.
        Exception: Where the code has a fault, the error as it came: Temporal fails the program's
            task, and not the program.

    """
    asked = _read(argument)
    line = _Line(asked)
    cancelled: BaseException | None = None
    try:
        failure = await _worked(asked, config, work, line)
    except workflow.ContinueAsNewError:
        failure = crash(_CONTINUED)
    except (GeneratorExit, KeyboardInterrupt, SystemExit):
        # None is an end of the work: Python drops the program, or the worker's process stops.
        raise
    except BaseException as error:
        if isinstance(error, Exception) and not workflow.is_failure_exception(error):
            # A fault of the code, which ends nothing.
            raise
        failure = _crashed(error)
        if workflow.cancellation_reason() is not None and is_cancelled_exception(error):
            failure, cancelled = crash(_CANCELLED), error
    # A cancel that comes while the word waits finds the work ended, and is not raised.
    # Of a program that Temporal's library drops from its memory nothing is said: the library
    # refuses every signal and every task of it, and this raises what the refusal is.
    word = asyncio.create_task(line.ended(failure))
    await _done(word)
    word.result()
    if cancelled is not None:
        raise cancelled


def _read(argument: RawValue) -> _Argument:
    """Returns what the program was started with, or raises what fails the program."""
    payload = argument.payload
    if payload.metadata.get("encoding") == PLAIN_JSON:
        try:
            return _Argument.model_validate_json(payload.data)
        except ValidationError:
            pass
    raise ApplicationError(_UNREAD, non_retryable=True)


async def _worked(
    asked: _Argument,
    config: type[ConfigT],
    work: Callable[[Mounted, ConfigT], Awaitable[object]],
    line: _Line,
) -> Failure | None:
    """Does the work, unless it is refused, and returns its failure, or none where it returned.

    It raises the work's own error where the work did not state it, and a cancel in the place of a
    group that holds nothing else, where the program was asked to cancel.
    """
    if workflow.info().continued_run_id is not None:
        return crash(_CONTINUED)
    if asked.secrets:
        return _unfound(asked.secrets[0].name)
    given = asked.given.config
    try:
        read = config.model_validate_json(json.dumps(given))
    except ValidationError as error:
        return given_violated(f"{asked.kind}@{asked.version}", error, given, config)
    job = Mounted(
        key=asked.key,
        trace=asked.trace,
        space=asked.space,
        run=asked.run,
        node=asked.node,
        _line=line,
    )
    try:
        await work(job, read)
    except BaseExceptionGroup as group:
        _, rest = group.split(is_cancelled_exception)
        if workflow.cancellation_reason() is None or rest is not None:
            raise
        # Temporal's library takes no group for a cancel.
        raise asyncio.CancelledError from group
    except Exception as error:
        if not _stated(error):
            raise
        return _failure(error)
    return None


def _stated(error: Exception) -> TypeGuard[StatedFailure]:
    """Returns whether an error is a `StatedFailure`, of the program's class or the worker's."""
    name = (StatedFailure.__module__, StatedFailure.__qualname__)
    return any((each.__module__, each.__qualname__) == name for each in type(error).__mro__)


def _failure(stated: StatedFailure) -> Failure:
    """Returns the failure that the work stated, or a crash where the form of a failure holds none.

    The work has ended with what it stated, so no error of it is left to Temporal as a fault.
    """
    try:
        return failure_of(stated)
    except Exception as error:  # noqa: BLE001 -- the work has ended, whatever its failure holds
        return _crashed(error)


def _crashed(error: BaseException) -> Failure:
    """Returns the failure of an error that the work did not state, with what caused it.

    The causes are those that Temporal's library holds of an error of its own, down to the last, and
    none is said twice: `raise error.cause from error` makes the two each other's cause. One that
    the code of an activity raised, which the library gives as an `ApplicationError`, is named by
    the type that it had there, and any other as Python names it.
    """
    texts = {id(error): said(error)}
    while (
        isinstance(error, TemporalError)
        and error.cause is not None
        and id(error.cause) not in texts
    ):
        error = error.cause
        text = said(error)
        if isinstance(error, ApplicationError) and error.type is not None:
            text = text.removeprefix("temporalio.exceptions.ApplicationError: ")
        texts[id(error)] = text
    return crash(", caused by ".join(texts.values()))


def _unfound(name: str) -> Failure:
    """Returns the failure of a configuration that reads a secret, of which a program finds none."""
    return Failure(
        type="secret.not_found",
        message=(
            f"No value of the secret `{name}` is found: the program of a mounted process is given "
            "no secret's value, which would stand in Temporal's history. Do the work that needs "
            "one in an activity, and take the read out of the node's `with`."
        ),
        details=SecretNotFound(name=name, what=SecretWhat.folder).model_dump(mode="json"),
        retryable=False,
    )


async def _done(doing: asyncio.Task[None]) -> asyncio.CancelledError | None:
    """Waits until a task is done, and returns the cancel that came meanwhile, if one did.

    The cancel is kept from the task, and what the task ended in is the caller's to read.
    """
    cancelled: asyncio.CancelledError | None = None
    while not doing.done():
        try:
            await workflow.wait([doing])
        except asyncio.CancelledError as cancel:
            cancelled = cancel
    return cancelled
