# SPDX-License-Identifier: Apache-2.0
"""How a worker serves, once `Worker.run` has started it: the loop of its calls and attempts.

`kinegraph.worker`'s head says the laws that the loop holds. No name of this module is the
package's own but `NotServed`, which `kinegraph.worker` gives.
"""

import asyncio
import hashlib
import logging
import os
import signal
import socket
from collections.abc import Sequence
from datetime import UTC, datetime
from functools import partial
from http import HTTPStatus
from pathlib import Path
from typing import Annotated, Protocol, TypeAlias, TypeVar, assert_never, get_args

from pydantic import Discriminator, JsonValue, Tag, TypeAdapter, ValidationError

from kinegraph.describe import Context
from kinegraph.handlers import crashed
from kinegraph.model import Model
from kinegraph.problem import Class
from kinegraph.runs.calls import (
    Beat,
    BeatReply,
    BeatVerdict,
    EffectJob,
    SettleReplyAccepted,
    SettleReplyEnded,
    SettleReplyLater,
    SettleReplyUnknown,
    SettleReplyViolated,
    Take,
    TakeReply,
)
from kinegraph.runs.secret import NotInForm
from kinegraph.server import Answered, Refused, Server, unread

# What the worker says of a wait and of an attempt that it ends.
_LOG = logging.getLogger(__name__)


class _UnboundedError(TypeError):
    """A field of `take`'s body whose model states no whole bounds: a fault of the package's own."""


def _bounds(field: str) -> tuple[int, int]:
    """Returns the least and the most that a field of `take`'s body takes, as its model states.

    Raises:
        _UnboundedError: Where the model states no whole number for either, which is a fault of
            the package's own, found as the module is imported.

    """
    stated: dict[str, object] = {}
    for held in Take.model_fields[field].metadata:
        for bound in ("ge", "le"):
            value: object = getattr(held, bound, None)
            if value is not None:
                stated[bound] = value
    least, most = stated.get("ge"), stated.get("le")
    if not (isinstance(least, int) and isinstance(most, int)):
        why = f"`Take.{field}` states no whole least and most, as `ge` and `le`, for the worker"
        raise _UnboundedError(why)
    return least, most


# How often a worker beats for an attempt, in seconds; worker §4 asks for every 30 at least.
_BEAT_SECONDS = 10.0

# How long a `take` asks the server to hold it, in seconds: the most that its model takes
# (worker §5).
_HOLD_SECONDS = _bounds("wait_seconds")[1]

# The first wait before a refused call is asked again, in seconds, and the longest.
_FIRST_WAIT = 1.0
_LAST_WAIT = 30.0

# What `settle` answers: the schema's `SettleReply`, one of this build's four cases or a later one.
_SettleReply: TypeAlias = (
    SettleReplyAccepted
    | SettleReplyEnded
    | SettleReplyUnknown
    | SettleReplyViolated
    | SettleReplyLater
)

# The case of what `settle` answers that each verdict of this build names, by the verdict that
# its model takes.
_SETTLE_CASES = {
    get_args(case.model_fields["verdict"].annotation)[0]: case.__name__
    for case in (SettleReplyAccepted, SettleReplyEnded, SettleReplyUnknown, SettleReplyViolated)
}


# The members of a reply, read as an object of any members before its verdict is known.
_MEMBERS: TypeAdapter[dict[str, object]] = TypeAdapter(dict[str, object])


def _settle_case(reply: object) -> str | None:
    """Returns the case of what `settle` answers that its verdict names, or none for no text.

    A verdict of this build names its own case, so that `violated` is read with its violation
    alone; any other text names the later case (versions §2). A model's union would read a known
    case that is not in its form as the later case, which holds what every case holds.
    """
    try:
        members = _MEMBERS.validate_python(reply)
    except ValidationError:
        return None
    verdict = members.get("verdict")
    if not isinstance(verdict, str):
        return None
    return _SETTLE_CASES.get(verdict, SettleReplyLater.__name__)


# The reader of what `settle` answers, through its verdict.
_SETTLED: TypeAdapter[_SettleReply] = TypeAdapter(
    Annotated[
        Annotated[SettleReplyAccepted, Tag(SettleReplyAccepted.__name__)]
        | Annotated[SettleReplyEnded, Tag(SettleReplyEnded.__name__)]
        | Annotated[SettleReplyUnknown, Tag(SettleReplyUnknown.__name__)]
        | Annotated[SettleReplyViolated, Tag(SettleReplyViolated.__name__)]
        | Annotated[SettleReplyLater, Tag(SettleReplyLater.__name__)],
        Discriminator(_settle_case),
    ]
)

# Why the work of an attempt is cancelled where the worker stops.
_STOPPED = "the worker stopped"

# The message of an attempt whose work ended cancelled where the worker did not cancel it.
_UNASKED = "The kind's code ended cancelled, which the worker did not ask for."

# The fewest and the most attempts that a worker holds at once: what `take` may ask for.
FEWEST_JOBS, MOST_JOBS = _bounds("max_jobs")

ReplyT = TypeVar("ReplyT", bound=Model)


class Carried(Protocol):
    """A kind that a worker carries, as `effect` makes one: its name, version, manifest and work."""

    @property
    def kind(self) -> str:
        """The kind's name, as a document writes it before the `@`."""
        ...

    @property
    def version(self) -> str:
        """The kind's version, as a document writes it after the `@`."""
        ...

    def manifest(self) -> str:
        """Returns the kind's manifest, as JSON text."""
        ...

    async def attempt(
        self, handed: EffectJob, *, secrets: Path | None = None
    ) -> dict[str, JsonValue]:
        """Does one attempt with the folder of secrets, and gives its body or raises `NotInForm`."""
        ...


class NotServed(Exception):  # noqa: N818 -- named as the package names a refusal, `NotStarted`
    """The refusal of a `take` that asking again does not mend, which a worker's `run()` ends with.

    A job not in form ends it as a reply not read. Within the loop it is the refusal of any call,
    and what a `beat` or a `settle` meets ends its attempt alone.

    It carries the refusal as a leaf says it (command line §5): `code`, its class, which is
    `not_found`, `refused`, `invalid_input` or `generic`; `reason`; `details`; and `fix`. The
    message is the refusal's sentence and what to do next.
    """

    def __init__(self, refused: Refused) -> None:
        """Holds the refusal that the worker ends with."""
        super().__init__(f"{refused.message} {refused.fix}")
        self.code = refused.code
        self.reason = refused.reason
        self.details = refused.details
        self.fix = refused.fix


class _Unavailable(Exception):  # noqa: N818 -- a `take` that the server holds no room for
    """A `take` that the server refused as `unavailable`, as it held as many requests as it may."""

    def __init__(self, wait: int | None, refusals: int) -> None:
        """Holds the refusal's wait in seconds, where it gives one, and the refusals counted."""
        super().__init__(wait)
        self.wait = wait
        self.refusals = refusals


class Serving:
    """One run of a worker on its event loop: the attempts that it holds, and how it ends."""

    def __init__(self, told: Server, carried: Sequence[Carried], max_jobs: int) -> None:
        """Holds what the worker was told, the kinds that it carries, its slots and its secrets."""
        self._told = told
        named = os.environ.get("KINEGRAPH_SECRETS")
        folder = Path(named) if named else None
        # The folder that the program runs in is read for a relative path alone, as in Rust's twin.
        self._secrets = folder if folder is None or folder.is_absolute() else Path.cwd() / folder
        self._carried = {(handler.kind, handler.version): handler for handler in carried}
        self._take = Take(
            protocol=1,
            name=socket.gethostname(),
            build="",
            kinds=[f"{handler.kind}@{handler.version}" for handler in carried],
            max_jobs=max_jobs,
        )
        self._held: set[asyncio.Task[None]] = set()
        self._ended = asyncio.Event()
        self._failure: BaseException | None = None

    async def served(self) -> None:
        """Serves until a signal stops it, a `take` is refused for good or a job is not in form."""
        loop = asyncio.get_running_loop()
        for stop in (signal.SIGINT, signal.SIGTERM):
            loop.add_signal_handler(stop, self._ended.set)
        taking = asyncio.create_task(self._taking())
        ending = asyncio.create_task(self._ended.wait())
        try:
            await asyncio.wait({taking, ending}, return_when=asyncio.FIRST_COMPLETED)
        finally:
            for stop in (signal.SIGINT, signal.SIGTERM):
                loop.remove_signal_handler(stop)
            for task in (ending, taking, *self._held):
                task.cancel()
            # Each attempt's slot counts until its work has ended, so the worker waits for each.
            await asyncio.gather(taking, *self._held, return_exceptions=True)
        if self._failure is None and taking.done() and not taking.cancelled():
            self._failure = taking.exception()
        if self._failure is not None:
            raise self._failure

    async def _taking(self) -> None:
        """Takes jobs while a slot is free, and starts an attempt at each."""
        quick = False
        refusals = 0
        rest_until = 0.0
        loop = asyncio.get_running_loop()
        while True:
            free = self._take.max_jobs - len(self._held)
            if not free:
                await asyncio.wait(self._held, return_when=asyncio.FIRST_COMPLETED)
                continue
            if not quick and loop.time() < rest_until:
                await asyncio.sleep(rest_until - loop.time())
                continue
            # After `unavailable`, one `take` holds nothing open, and the next holds again once
            # the refusal's wait has passed (worker §5).
            hold = 0 if quick else _HOLD_SECONDS
            quick = False
            body = self._take.model_copy(update={"max_jobs": free, "wait_seconds": hold})
            try:
                taken = await self._called("take", body, TakeReply, hold, refusals)
            except _Unavailable as refused:
                quick = True
                refusals = refused.refusals
                rest_until = loop.time() + (refused.wait or 0)
                continue
            refusals = 0
            # Every deadline of the reply is read before any job of it starts (the laws of
            # `kinegraph.worker`).
            deadlines = [_deadline(job.root) for job in taken.jobs]
            for job, deadline in zip(taken.jobs, deadlines, strict=True):
                self._start(job.root, deadline)

    def _start(self, job: EffectJob, deadline: datetime) -> None:
        """Starts an attempt at a job, or says that its kind is not carried, and settles nothing.

        The attempt is given the job's deadline as it was read with the reply.
        """
        handler = self._carried.get((job.kind, job.version))
        if handler is None:
            _LOG.warning(
                "the job of the attempt at %s is of a kind that the worker does not carry: it "
                "settles nothing, and its attempt ends as lost",
                _named(job),
            )
            return
        # Set by the attempt's own `finally`, which says why its work is cancelled where it is.
        ended_itself = asyncio.Event()
        task = asyncio.create_task(self._attempt(handler, job, deadline, ended_itself))
        self._held.add(task)
        task.add_done_callback(partial(self._attempted, job, ended_itself))

    def _attempted(
        self, job: EffectJob, ended_itself: asyncio.Event, task: asyncio.Task[None]
    ) -> None:
        """Frees an attempt's slot, and ends the worker with what the attempt raised, if anything.

        An attempt raises `NotServed` where its job is not in form, as a reply not read, and
        anything else only as a fault of the package's own: what its `beat` or its `settle` meets
        ends the attempt alone, and it raises nothing for it. An attempt whose task the stop
        cancelled before its first step never ran its own `finally`, so it is said here, as one
        cancelled later is: a stop runs no step of a handler.
        """
        self._held.discard(task)
        if task.cancelled() and not ended_itself.is_set():
            _LOG.warning("the work of the attempt at %s is cancelled: %s", _named(job), _STOPPED)
        if not task.cancelled() and (error := task.exception()) is not None:
            self._failure = self._failure or error
            self._ended.set()

    async def _attempt(
        self, handler: Carried, job: EffectJob, deadline: datetime, ended_itself: asyncio.Event
    ) -> None:
        """Does one attempt at a job: its work, a beat while it runs, and its settlement.

        Its deadline is the one that was read with the reply, before any job of it started.
        """
        work = asyncio.create_task(handler.attempt(job, secrets=self._secrets))
        why = _STOPPED
        left = (deadline - datetime.now(UTC)).total_seconds()
        try:
            async with asyncio.timeout(left):
                ended = await self._beaten(job, work)
                if ended is None and work.cancelled():
                    _LOG.warning(
                        "the work of the attempt at %s ended cancelled, which the worker did not "
                        "ask for: the attempt fails as `attempt.crashed`",
                        _named(job),
                    )
                    await self._settled(job, crashed(job, _UNASKED))
                    return
                if ended is None:
                    try:
                        body = work.result()
                    except NotInForm as unformed:
                        raise NotServed(unread(HTTPStatus.OK.value)) from unformed
                    await self._settled(job, body)
                    return
                why = ended
        except TimeoutError:
            why = "its deadline passed"
        finally:
            ended_itself.set()
            if not work.done():
                work.cancel()
                _LOG.warning("the work of the attempt at %s is cancelled: %s", _named(job), why)
                await asyncio.wait({work})

    async def _beaten(self, job: EffectJob, work: asyncio.Task[dict[str, JsonValue]]) -> str | None:
        """Beats for an attempt until its work ends, and returns none then, or why its work ends.

        A verdict that this build does not know ends the work as `stop` does, and so does a beat
        refused for good or whose reply is not read, which ends the attempt alone (worker §3).
        """
        beat = Beat(protocol=1, key=job.key, attempt=job.attempt)
        while True:
            done, _ = await asyncio.wait({work}, timeout=_BEAT_SECONDS)
            if done:
                return None
            try:
                answered = await self._called("beat", beat, BeatReply)
            except NotServed as refused:
                why = f"its beat was {_refused_as(refused)}"
                if work.done():
                    _LOG.warning("the attempt at %s settles nothing: %s", _named(job), why)
                return why
            # A verdict is this build's or a later one's text, so no closed set is matched here.
            verdict = answered.verdict
            if verdict == BeatVerdict.go_on:
                continue
            why = f"its beat was answered `{verdict}`"
            if verdict in {BeatVerdict.stop, BeatVerdict.unknown}:
                return why
            return f"{why}, a verdict that this build does not know"

    async def _settled(self, job: EffectJob, body: Model | dict[str, JsonValue]) -> None:
        """Settles an attempt, and says so where what was settled did not pass.

        A verdict that this build does not know does nothing more, as `accepted` does, and nor does
        a settlement refused for good or whose reply is not read, which the worker says (worker §3).
        """
        try:
            answered = await self._called("settle", body, _SETTLED)
        except NotServed as refused:
            _LOG.warning(
                "the settlement of the attempt at %s was %s: nothing more is done for the attempt",
                _named(job),
                _refused_as(refused),
            )
            return
        if isinstance(answered, SettleReplyViolated):
            # The violation's place is not said: its steps can be keys of the result, which are
            # the run's content (security §4). The reply and the run's record keep it.
            violation = answered.violation
            _LOG.warning(
                "the settlement of the attempt at %s did not pass, and the attempt failed: %s "
                "expected, and %s found",
                _named(job),
                violation.expected,
                violation.found,
            )

    async def _called(
        self,
        name: str,
        body: Model | dict[str, JsonValue],
        reply: type[ReplyT] | TypeAdapter[ReplyT],
        hold: int = 0,
        refusals: int = 0,
    ) -> ReplyT:
        """Returns the reply to a call, asked again while asking again may mend its refusal.

        The refusals are counted from the one that the worker said it waits after: a `take` asked
        at once after `unavailable` starts from the count of the one before it, so that across it
        the worker says once that it waits, and once that the call is answered again; where it is
        refused, its wait, if the refusal gives none, goes on doubling from that count.

        Raises:
            NotServed: Where the server refused it in a way that asking again does not mend.
            _Unavailable: Where it is a `take` that the server holds no room for.

        """
        while True:
            outcome = await self._told.call(Context.runs, name, body, reply, wait_seconds=hold)
            if isinstance(outcome, Answered):
                if refusals:
                    counted = "1 refusal" if refusals == 1 else f"{refusals} refusals"
                    _LOG.warning("`%s` is answered again, after %s", name, counted)
                return outcome.reply
            if not _mended(outcome.code):
                raise NotServed(outcome)
            # A `take` that held nothing open, and is refused as `unavailable` too, waits as any.
            if name == "take" and outcome.reason == "unavailable" and hold:
                raise _Unavailable(outcome.retry_after_seconds, refusals + 1 if refusals else 0)
            wait = outcome.retry_after_seconds
            if wait is None:
                wait = min(_FIRST_WAIT * 2**refusals, _LAST_WAIT)
            if not refusals:
                _LOG.warning(
                    "`%s` is refused as `%s`: asking again after %s seconds, and again until it "
                    "is answered",
                    name,
                    outcome.reason,
                    wait,
                )
            refusals += 1
            # A stop ends the wait, as it cancels the task that waits.
            await asyncio.sleep(wait)


def _mended(code: Class) -> bool:
    """Returns whether asking again may mend a refusal of the class (API §4)."""
    match code:
        case Class.transient | Class.unauthenticated:
            return True
        case Class.not_found | Class.refused | Class.invalid_input | Class.generic:
            return False
        case _:
            assert_never(code)


def _refused_as(refused: NotServed) -> str:
    """Returns how a line says a call's refusal for good: by its reason and its class.

    Nothing of its details is said, which are of the reply's body (security §4).
    """
    return f"refused for good, as `{refused.reason}` of the class `{refused.code}`"


def _deadline(job: EffectJob) -> datetime:
    """Returns the instant by which a job's attempt must be settled, read as its reply is read.

    Raises:
        NotServed: Where the deadline has an instant's form and names no instant, as a thirteenth
            month does, so that the reply that holds it is a reply not read (the laws of
            `kinegraph.worker`), as a job not in form is.

    """
    try:
        return datetime.fromisoformat(job.deadline).astimezone(UTC)
    except ValueError as unread_instant:
        raise NotServed(unread(HTTPStatus.OK.value)) from unread_instant


def _named(job: EffectJob) -> str:
    """Returns how a line names an attempt: its run, its node and its tag's SHA-256 (security §4).

    A job's key holds its tag, and a tag may hold an id from outside the run, so no line writes
    either as it is, nor anything else of the job.
    """
    tag = hashlib.sha256(job.tag.encode()).hexdigest()
    return f"run `{job.run}`, node `{job.node}`, tag {tag}"
