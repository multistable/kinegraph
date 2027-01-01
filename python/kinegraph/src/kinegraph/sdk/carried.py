# SPDX-License-Identifier: Apache-2.0
"""What a worker carries, under either runner: its kinds, its folder of secrets and its lines.

A worker over HTTP, which `kinegraph.sdk.serving` runs, and one for the Temporal runner, which
`kinegraph.sdk.temporal` runs, carry the same kinds in the same way. Each takes its handlers sorted
by kind and then by version, and ends the program where two are of one kind and version; each
answers `--manifests` with the same lock file; each refuses to start with no kind or with a number
of slots that a `take` cannot ask for; each finds its secrets under the folder that
`KINEGRAPH_SECRETS` named at its start; each beats at one pace; and each names an attempt in its
lines by its run, its node and its tag's SHA-256 alone (security §4). This module holds those once,
below both loops.
"""

import asyncio
import hashlib
import itertools
import logging
import os
import sys
from collections.abc import Sequence
from pathlib import Path
from typing import NoReturn, Protocol

from pydantic import JsonValue

from kinegraph.formats.graphs import manifest
from kinegraph.formats.model import bounds
from kinegraph.formats.runs.calls import EffectJob, SettleFailure, Take
from kinegraph.sdk.handlers import crashed
from kinegraph.server import NotStarted

# What a worker says of an attempt that it ends.
_LOG = logging.getLogger(__name__)

BEAT_SECONDS = 10.0
"""How often a worker beats for an attempt, in seconds; worker §4 asks for every 30 at least."""

# The message of an attempt whose work ended cancelled where the worker did not cancel it.
_UNASKED = "The kind's code ended cancelled, which the worker did not ask for."

# The fewest and the most attempts that a worker holds at once: what `take` may ask for.
FEWEST_JOBS, MOST_JOBS = bounds(Take, "max_jobs")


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


def judged(handlers: Sequence[Carried], max_jobs: int) -> list[Carried]:
    """Returns the kinds that a program carries, sorted, once what its arguments ask is answered.

    Two handlers of one kind and version end the program first; then `--manifests`, as the last
    argument, is answered, which ends it too; then a worker of no kind, or of a number of slots
    that a `take` cannot ask for, is refused. Nothing that a worker is told is read.

    Raises:
        SystemExit: Where the program ends, as `kinds` and `manifests` end it.
        NotStarted: As `unstarted` refuses the worker.

    """
    carried = kinds(handlers)
    if sys.argv[1:][-1:] == ["--manifests"]:
        manifests(carried)
    unstarted(carried, max_jobs)
    return carried


def kinds(handlers: Sequence[Carried]) -> list[Carried]:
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


def manifests(carried: Sequence[Carried]) -> NoReturn:
    """Writes the lock file of the kinds' manifests as one line to standard output, and ends.

    The kinds are those that `kinds` sorted. The program ends with status 0 (manifest §5).
    """
    written: list[manifest.Effect | manifest.Process | manifest.Trigger] = [
        manifest.Effect.model_validate_json(handler.manifest()) for handler in carried
    ]
    line = manifest.LockFile(lock=1, kinds=written).written()
    sys.stdout.flush()
    sys.stdout.buffer.write(line.encode() + b"\n")
    sys.stdout.buffer.flush()
    raise SystemExit(0)


def unstarted(carried: Sequence[Carried], max_jobs: int) -> None:
    """Refuses a worker that carries no kind, or whose `max_jobs` a `take` cannot ask for.

    Raises:
        NotStarted: For either, as `invalid_argument`.

    """
    if not carried:
        why = "the worker carries no kind: give it one kind at least"
        details = {"argument": "handlers", "expected": "one kind at least"}
        raise NotStarted(why, reason="invalid_argument", details=details)
    if not FEWEST_JOBS <= max_jobs <= MOST_JOBS:
        expected = f"a whole number from {FEWEST_JOBS} to {MOST_JOBS}"
        why = f"`max_jobs` is {max_jobs}: name {expected}"
        details = {"argument": "max_jobs", "expected": expected}
        raise NotStarted(why, reason="invalid_argument", details=details)


def secrets() -> Path | None:
    """Returns the folder of secrets that `KINEGRAPH_SECRETS` names, or none (worker §2).

    The folder that the program runs in is read for a relative path alone, as in Rust's twin.
    """
    named = os.environ.get("KINEGRAPH_SECRETS")
    folder = Path(named) if named else None
    return folder if folder is None or folder.is_absolute() else Path.cwd() / folder


class Placed(Protocol):
    """What a job says of where its work stands, which is what a line names an attempt by."""

    @property
    def run(self) -> str:
        """The run's id."""
        ...

    @property
    def node(self) -> str:
        """The firing's node."""
        ...

    @property
    def tag(self) -> str:
        """The firing's tag."""
        ...


def named(job: Placed) -> str:
    """Returns how a line names an attempt: its run, its node and its tag's SHA-256 (security §4).

    A job's key holds its tag, and a tag may hold an id from outside the run, so no line writes
    either as it is, nor anything else of the job.
    """
    tag = hashlib.sha256(job.tag.encode()).hexdigest()
    return f"run `{job.run}`, node `{job.node}`, tag {tag}"


def not_carried(attempt: str) -> None:
    """Says that the job of an attempt, named as a line names it, is of a kind not carried.

    The worker gives nothing back for it, and its attempt ends as one that nobody settles ends:
    lost, or past its deadline (worker §4).
    """
    _LOG.warning(
        "the job of the attempt at %s is of a kind that the worker does not carry: it gives "
        "nothing back for the attempt",
        attempt,
    )


def ended(
    job: EffectJob, work: asyncio.Task[dict[str, JsonValue]]
) -> SettleFailure | dict[str, JsonValue]:
    """Returns the body of an attempt whose work has ended of itself.

    Work that ended cancelled, where the worker did not cancel it, as a handler that raises
    `CancelledError` does, fails the attempt as `attempt.crashed` (errors §3.1), and is said.

    Raises:
        NotInForm: Where the job is not in form, as `Carried.attempt` raises it.

    """
    if work.cancelled():
        _LOG.warning(
            "the work of the attempt at %s ended cancelled, which the worker did not ask for: "
            "the attempt fails as `attempt.crashed`",
            named(job),
        )
        return crashed(job, _UNASKED)
    return work.result()
