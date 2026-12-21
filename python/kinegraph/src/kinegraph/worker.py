# SPDX-License-Identifier: Apache-2.0
"""What a worker's program runs: the kinds that it carries, its lock file and the jobs it takes.

A program carries its kinds in one `Worker`, and calls `run()`. Started with `--manifests` as its
last argument, the program writes the lock file of its kinds' manifests and ends (manifest §5),
before it reads anything that a worker is told. Otherwise it is a worker (worker §1 to §5). It is
told its server, its space and its credential where it starts, and asks the server for jobs of its
kinds; for each job it is handed, it does one attempt, beats for it while the work runs, and settles
it.

Laws:
- a job is asked for only where a slot is free, and a slot counts until its attempt is over: its
  settlement answered, or its work ended where it settles nothing;
- the work of an attempt whose beat is answered `stop` or `unknown`, or whose deadline passes, is
  cancelled, and the attempt settles nothing (worker §3, §4);
- work that ends cancelled where the worker did not cancel it, as a handler that raises
  `CancelledError` does, fails its attempt as `attempt.crashed` (errors §3.1);
- a call that is refused as `transient` or `unauthenticated`, or that no reply came to, is asked
  again, after the refusal's wait or else a wait that doubles from 1 second to 30; any other
  refusal ends `run()` with `NotServed`, and so does a job handed out that is not one as worker
  §2 writes it, as a reply that is not read;
- each attempt finds its secrets under the folder that `KINEGRAPH_SECRETS` named when the worker
  started, and what it settles holds none of their values, each withheld (worker §2);
- a `take` that holds and is refused as `unavailable` is asked once more at once, holding nothing
  open, and holds again once the refusal's wait has passed (worker §5); that one refused as
  `unavailable` too is asked again as any refusal that may mend is, and across it the worker says
  once that it waits and once that the call is answered again;
- a line that the worker says of an attempt names it by its run, its node and its tag's SHA-256,
  and nothing else of the job, and says a violation without its place (security §4);
- a stopped worker takes nothing more, cancels the work of its attempts and settles nothing: the
  engine ends them as lost or timed out, and the node's `retry` tries them again (worker §4).

The handlers run on the worker's one event loop, beside its calls. A handler that holds the loop,
as code that is not `async` does, holds the beats of every attempt for as long, and one that holds
it for 90 seconds loses them all (worker §4).
"""

import asyncio
import hashlib
import itertools
import logging
import os
import signal
import socket
import sys
from collections.abc import Sequence
from datetime import UTC, datetime
from http import HTTPStatus
from pathlib import Path
from typing import Protocol, TypeVar, assert_never

from pydantic import TypeAdapter

from kinegraph.describe import Context
from kinegraph.graphs import manifest
from kinegraph.handlers import crashed
from kinegraph.model import Model
from kinegraph.problem import Class
from kinegraph.runs.calls import (
    Beat,
    BeatReply,
    BeatVerdict,
    EffectJob,
    SettleReplyVerdict,
    SettleReplyViolated,
    Take,
    TakeReply,
)
from kinegraph.runs.secret import NotInForm
from kinegraph.server import Answered, NotStarted, Refused, Server, unread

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

# What `settle` answers: the schema's `SettleReply`, which is one of these two.
_SETTLED: TypeAdapter[SettleReplyVerdict | SettleReplyViolated] = TypeAdapter(
    SettleReplyVerdict | SettleReplyViolated
)

# The message of an attempt whose work ended cancelled where the worker did not cancel it.
_UNASKED = "The kind's code ended cancelled, which the worker did not ask for."

# The fewest and the most attempts that a worker holds at once: what `take` may ask for.
_FEWEST_JOBS, _MOST_JOBS = _bounds("max_jobs")

ReplyT = TypeVar("ReplyT", bound=Model)


class _Carried(Protocol):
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

    async def attempt(self, handed: EffectJob, *, secrets: Path | None = None) -> str:
        """Does one attempt at a job, with the folder of secrets, and returns the body it settles.

        Raises:
            NotInForm: Where the job is not one as worker §2 writes it.

        """
        ...


class NotServed(Exception):  # noqa: N818 -- named as the package names a refusal, `NotStarted`
    """The refusal of a call that asking again does not mend, which a worker's `run()` ends with.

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


class Worker:
    """The kinds that one program carries, and how it is run.

    A program makes one of its kinds' handlers, each an `Effect`, and calls `run()`:

        Worker([refund, fee]).run()
    """

    def __init__(
        self,
        handlers: Sequence[_Carried],
        *,
        server: str | None = None,
        space: str | None = None,
        max_jobs: int = 1,
    ) -> None:
        """Holds the kinds that the program carries, each made by `effect`, and what it names.

        Args:
            handlers: The kinds, one for each kind and version.
            server: The server's address, which wins over `KINEGRAPH_SERVER`.
            space: The space whose jobs the worker takes, which wins over `KINEGRAPH_SPACE`.
            max_jobs: How many attempts the worker holds at once, within the bounds that `Take`
                states for its `max_jobs`.

        """
        self._handlers = tuple(handlers)
        self._server = server
        self._space = space
        self._max_jobs = max_jobs

    def run(self) -> None:
        """Runs the program as its arguments ask.

        Started with `--manifests` as its last argument, it writes one line to standard output, the
        lock file of its kinds' manifests, sorted by kind and then by version, each compared as
        text, and ends with status 0. It reads nothing that a worker is told, takes no job and asks
        no server. Where two of its kinds are of one kind and version, it writes nothing there,
        says why on standard error, and ends with status 1 (manifest §5). It is called from the
        program's main thread, as it ends the program: from another thread, `SystemExit` ends that
        thread alone, and a program that carries two of one kind ends with status 0 and no word.

        Started otherwise, it is a worker until `SIGINT` or `SIGTERM` stops it, and then returns.
        It finds the secrets of its jobs under the folder that `KINEGRAPH_SECRETS` names, read once
        here, and a path that is not absolute from the folder that the program runs in now; what is
        named is judged at each attempt that reads a secret, and none is named where the variable
        is unset or empty (worker §2).

        Raises:
            NotStarted: Where it carries no kind, or `max_jobs` is not within the bounds that
                `Take` states for it, each as `invalid_argument`, or where what the worker is
                told would refuse a leaf of the command line.
            NotServed: Where the server refused a call in a way that asking again does not mend,
                or handed out a job that is not one as worker §2 writes it, which is refused as
                a reply that is not read is.

        """
        carried = _carried(self._handlers)
        if sys.argv[1:][-1:] == ["--manifests"]:
            kinds: list[manifest.Effect | manifest.Process | manifest.Trigger] = [
                manifest.Effect.model_validate_json(handler.manifest()) for handler in carried
            ]
            line = manifest.LockFile(lock=1, kinds=kinds).written()
            sys.stdout.flush()
            sys.stdout.buffer.write(line.encode() + b"\n")
            sys.stdout.buffer.flush()
            raise SystemExit(0)
        if not carried:
            why = "the worker carries no kind: give it one handler at least"
            details = {"argument": "handlers", "expected": "one handler at least"}
            raise NotStarted(why, reason="invalid_argument", details=details)
        if not _FEWEST_JOBS <= self._max_jobs <= _MOST_JOBS:
            expected = f"a whole number from {_FEWEST_JOBS} to {_MOST_JOBS}"
            why = f"`max_jobs` is {self._max_jobs}: name {expected}"
            details = {"argument": "max_jobs", "expected": expected}
            raise NotStarted(why, reason="invalid_argument", details=details)
        told = Server.told(self._server, self._space, os.environ)
        named = os.environ.get("KINEGRAPH_SECRETS")
        secrets = Path.cwd() / named if named else None
        asyncio.run(_Serving(told, carried, self._max_jobs, secrets).served())


def _carried(handlers: Sequence[_Carried]) -> list[_Carried]:
    """Returns the kinds sorted by kind and then by version, or ends the program where two are one.

    The program ends with the reason, which Python says on standard error.
    """
    carried = sorted(handlers, key=lambda handler: (handler.kind, handler.version))
    for first, second in itertools.pairwise(carried):
        if (first.kind, first.version) == (second.kind, second.version):
            why = (
                f"`{first.kind}@{first.version}` is carried by two handlers: a worker carries one "
                "handler for each kind and version, and its lock file one manifest for each"
            )
            raise SystemExit(why)
    return carried


class _Unavailable(Exception):  # noqa: N818 -- a `take` that the server holds no room for
    """A `take` that the server refused as `unavailable`, as it held as many requests as it may."""

    def __init__(self, wait: int | None, refusals: int) -> None:
        """Holds the refusal's wait in seconds, where it gives one, and the refusals counted."""
        super().__init__(wait)
        self.wait = wait
        self.refusals = refusals


class _Serving:
    """One run of a worker on its event loop: the attempts that it holds, and how it ends."""

    def __init__(
        self, told: Server, carried: Sequence[_Carried], max_jobs: int, secrets: Path | None
    ) -> None:
        """Holds what the worker was told, the kinds that it carries, its slots and its secrets."""
        self._told = told
        self._secrets = secrets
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
        """Serves until a signal stops the worker, or until a call is refused for good."""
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
                taken = await self._called("take", body.written(), TakeReply, hold, refusals)
            except _Unavailable as refused:
                quick = True
                refusals = refused.refusals
                rest_until = loop.time() + (refused.wait or 0)
                continue
            refusals = 0
            for job in taken.jobs:
                self._start(job.root)

    def _start(self, job: EffectJob) -> None:
        """Starts an attempt at a job, or says that its kind is not carried, and settles nothing."""
        handler = self._carried.get((job.kind, job.version))
        if handler is None:
            _LOG.warning(
                "the job of the attempt at %s is of a kind that the worker does not carry: it "
                "settles nothing, and its attempt ends as lost",
                _named(job),
            )
            return
        task = asyncio.create_task(self._attempt(handler, job))
        self._held.add(task)
        task.add_done_callback(self._attempted)

    def _attempted(self, task: asyncio.Task[None]) -> None:
        """Frees an attempt's slot, and ends the worker where the attempt was refused for good."""
        self._held.discard(task)
        if not task.cancelled() and (error := task.exception()) is not None:
            self._failure = self._failure or error
            self._ended.set()

    async def _attempt(self, handler: _Carried, job: EffectJob) -> None:
        """Does one attempt at a job: its work, a beat while it runs, and its settlement."""
        # The deadline is read before the work starts, so that one that cannot be read starts none.
        deadline = datetime.fromisoformat(job.deadline).astimezone(UTC)
        work = asyncio.create_task(handler.attempt(job, secrets=self._secrets))
        why = "the worker stopped"
        left = (deadline - datetime.now(UTC)).total_seconds()
        try:
            async with asyncio.timeout(left):
                said = await self._beaten(job, work)
                if said is None and work.cancelled():
                    _LOG.warning(
                        "the work of the attempt at %s ended cancelled, which the worker did not "
                        "ask for: the attempt fails as `attempt.crashed`",
                        _named(job),
                    )
                    await self._settled(job, crashed(job, _UNASKED).written())
                    return
                if said is None:
                    try:
                        body = work.result()
                    except NotInForm as unformed:
                        raise NotServed(unread(HTTPStatus.OK)) from unformed
                    await self._settled(job, body)
                    return
                why = f"its beat was answered `{said}`"
        except TimeoutError:
            why = "its deadline passed"
        except NotServed:
            why = "its beat was refused for good"
            raise
        finally:
            if not work.done():
                work.cancel()
                _LOG.warning("the work of the attempt at %s is cancelled: %s", _named(job), why)
                await asyncio.wait({work})

    async def _beaten(self, job: EffectJob, work: asyncio.Task[str]) -> BeatVerdict | None:
        """Beats for an attempt until its work ends, and returns none then, or what ended it."""
        beat = Beat(protocol=1, key=job.key, attempt=job.attempt).written()
        while True:
            done, _ = await asyncio.wait({work}, timeout=_BEAT_SECONDS)
            if done:
                return None
            answered = await self._called("beat", beat, BeatReply)
            match answered.verdict:
                case BeatVerdict.go_on:
                    continue
                case BeatVerdict.stop | BeatVerdict.unknown:
                    return answered.verdict
                case _:
                    assert_never(answered.verdict)

    async def _settled(self, job: EffectJob, body: str) -> None:
        """Settles an attempt, and says so where what was settled did not pass."""
        answered = await self._called("settle", body, _SETTLED)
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
        body: str,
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
            outcome = await self._told.call(Context.runs, name, body, reply, hold_seconds=hold)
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


def _named(job: EffectJob) -> str:
    """Returns how a line names an attempt: its run, its node and its tag's SHA-256 (security §4).

    A job's key holds its tag, and a tag may hold an id from outside the run, so no line writes
    either as it is, nor anything else of the job.
    """
    tag = hashlib.sha256(job.tag.encode()).hexdigest()
    return f"run `{job.run}`, node `{job.node}`, tag {tag}"
