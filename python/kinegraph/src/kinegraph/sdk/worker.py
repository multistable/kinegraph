# SPDX-License-Identifier: Apache-2.0
"""What a worker's program runs: the kinds that it carries, its lock file and the jobs it takes.

A program carries its kinds in one `Worker`, and calls `run()`. Started with `--manifests` as its
last argument, the program writes the lock file of its kinds' manifests and ends (manifest §5),
before it reads anything that a worker is told. Otherwise it is a worker (worker §1 to §5), for the
runner that `KINEGRAPH_RUNNER_KIND` names. For the local runner it is told its server, its space
and its credential where it starts, and asks the server for jobs of its kinds; for each job it is
handed, it does one attempt, beats for it while the work runs, and settles it. For the Temporal
runner it hands its kinds to `kinegraph.sdk.temporal`, whose head says that worker's laws.

Laws of the runner that a worker serves:
- `KINEGRAPH_RUNNER_KIND` is read as a server reads it (settings §2): `local`, which it is where it
  is not set, or `temporal`, and any other value, an empty one among them, does not start the
  worker;
- a worker told `temporal` where Temporal's library is not installed does not start, and says what
  installs it;
- a worker reads nothing that it is told for the other runner, by a variable or by its code: for
  the Temporal runner no server, no space and no credential, and for the local runner nothing of
  Temporal's rows (settings §2), nor does it load Temporal's library.

Laws of a worker for the local runner:
- a job is asked for only where a slot is free, and a slot counts until its attempt is over: its
  settlement answered, or its work ended where it settles nothing;
- the work of an attempt whose beat is answered `stop`, `unknown` or a verdict that this build
  does not know, or whose deadline passes, is cancelled, and the attempt settles nothing (worker
  §3, §4); a settlement answered with a verdict that this build does not know does nothing more
  for the attempt, as `accepted` does (worker §3);
- work that ends cancelled where the worker did not cancel it, as a handler that raises
  `CancelledError` does, fails its attempt as `attempt.crashed` (errors §3.1);
- a call that is refused as `transient` or `unauthenticated`, or that no reply came to, is asked
  again, after the refusal's wait or else a wait that doubles from 1 second to 30;
- a `beat` or a `settle` that is refused otherwise, or whose reply is not read, as one to `settle`
  whose verdict is known and that is not in that verdict's form, or one to either whose `verdict`
  is no text, ends its attempt alone, as a verdict that this build does not know does (worker
  §3): the work of an attempt whose beat meets it is cancelled and the attempt settles nothing,
  nothing more is done for one whose settlement meets it, and the worker says so once and goes
  on;
- a `take` that is refused otherwise ends `run()` with `NotServed`, and so does a job not in form,
  as a reply not read, and a `take` reply that holds a job that this build cannot read, which is
  that refusal already: the worker stops taking, cancels the work of every attempt that it
  holds, and settles nothing;
- each attempt finds its secrets under the folder that `KINEGRAPH_SECRETS` named at the start,
  and each of their values, where it stands as it was given, is withheld from what it settles
  (worker §2);
- a `take` that holds and is refused as `unavailable` is asked once more at once, holding nothing
  open, and holds again once the refusal's wait has passed (worker §5); that one refused as
  `unavailable` too is asked again as any refusal that may mend is, and across it the worker says
  once that it waits and once that the call is answered again;
- a line that the worker says of an attempt names it by its run, its node and its tag's SHA-256,
  and nothing else of the job, and says a violation without its place (security §4);
- a stopped worker takes nothing more, cancels the work of its attempts and settles nothing: the
  engine ends them as lost or timed out, and the node's `retry` tries them again (worker §4); it
  says so of every attempt that it was handed, whether or not the attempt's task had begun, and
  a stop runs no step of a handler.

This build leaves out a beat while a settlement is asked again, in both libraries: a `settle`
refused for more than 90 seconds loses its attempt, against worker §4.

A deadline in the year `0000` is an instant by types §2.6, which the Rust library reads, and
Python's `datetime` has no such year, so this worker takes a `take` reply that holds one as a
reply not read. No server writes that year.

The handlers run on the worker's one event loop, beside its calls. A handler that holds the loop,
as code that is not `async` does, holds the beats of every attempt for as long, and one that holds
it for 90 seconds loses them all (worker §4).
"""

import asyncio
import os
from collections.abc import Mapping, Sequence
from typing import Literal

from kinegraph.sdk.carried import Carried, judged
from kinegraph.sdk.serving import NotServed, Serving
from kinegraph.server import NotStarted, Server

__all__ = ["NotServed", "Worker"]

# The variable that names the runner, the one of `runner.kind` (settings §2), and what it takes.
_RUNNER_KIND = "KINEGRAPH_RUNNER_KIND"
_RUNNERS = "`local` or `temporal`"


class Worker:
    """The kinds that one program carries, and how it is run.

    A program makes one of its kinds' handlers, each an `Effect`, and calls `run()`:

        Worker([refund, fee]).run()

    It serves the runner that `KINEGRAPH_RUNNER_KIND` names. For the Temporal runner it is told
    Temporal by its variables alone (worker §5), and asks on the queue of each namespace of its
    kinds, by the namespace's own name. A program whose server names its queues is written with
    `kinegraph.sdk.temporal.Worker`, which takes `queues`.
    """

    def __init__(
        self,
        handlers: Sequence[Carried],
        *,
        server: str | None = None,
        space: str | None = None,
        max_jobs: int = 1,
    ) -> None:
        """Holds the kinds that the program carries, each made by `effect`, and what it names.

        Args:
            handlers: The kinds, one for each kind and version.
            server: The server's address, which wins over `KINEGRAPH_SERVER`. A worker for the
                Temporal runner does not read it.
            space: The space whose jobs the worker takes, which wins over `KINEGRAPH_SPACE`. A
                worker for the Temporal runner does not read it, since a queue of its namespace's
                own name serves every space (temporal §5, "Which queue").
            max_jobs: How many attempts the worker holds at once, within the bounds that `Take`
                states for its `max_jobs`: over HTTP in all, and for the Temporal runner on each
                of its queues (worker §5).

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

        Started otherwise, it is a worker for the runner that `KINEGRAPH_RUNNER_KIND` names, until
        `SIGINT` or `SIGTERM` stops it, and then returns. For the Temporal runner,
        `kinegraph.sdk.temporal.Worker.run` says what a stopped worker waits for, and what goes on
        after it has returned.
        It finds its jobs' secrets under the folder that `KINEGRAPH_SECRETS` names, read once here,
        a relative path from the folder that it runs in now, and judged at each attempt that reads
        a secret; none is named where the variable is unset or empty (worker §2).

        Raises:
            NotStarted: Where it carries no kind, or `max_jobs` is not within the bounds that
                `Take` states for it, each as `invalid_argument`; where `KINEGRAPH_RUNNER_KIND`
                names no runner, or names `temporal` and Temporal's library is not installed, each
                as `invalid_variable`; or where what the worker is told would refuse a leaf of the
                command line, or, for the Temporal runner, would refuse a server of that runner.
            NotServed: Where the server refused a `take` in a way that asking again does not
                mend; a job not in form, or a `take` reply that holds a job that this build cannot
                read, is a reply that is not read. What a `beat` or a `settle` meets ends its
                attempt alone.
            ImportError: Where it is told `temporal`, and Temporal's library is found and does not
                load: a module that it needs, or a part of it, is missing, as a
                `ModuleNotFoundError`, or cannot be loaded, as one built for another machine; each
                as Python says it.
            RuntimeError: As `kinegraph.sdk.temporal.Worker` raises it, for the Temporal runner.
            ValueError: As `kinegraph.sdk.temporal.Worker` raises it, for the Temporal runner.

        """
        carried = judged(self._handlers, self._max_jobs)
        match _runner(os.environ):
            case "local":
                told = Server.told(self._server, self._space, os.environ)
                asyncio.run(Serving(told, carried, self._max_jobs).served())
            case "temporal":
                _served_on_temporal(carried, self._max_jobs)


def _runner(environ: Mapping[str, str]) -> Literal["local", "temporal"]:
    """Returns the runner that the variable names, or the local one where it is not set.

    Raises:
        NotStarted: As `invalid_variable`, where it holds anything but one of the two words.

    """
    told = environ.get(_RUNNER_KIND)
    if told is None or told == "local":
        return "local"
    if told == "temporal":
        return "temporal"
    why = f"{_RUNNER_KIND} holds what it does not take: set it to {_RUNNERS}, or unset it"
    details = {"variable": _RUNNER_KIND, "expected": _RUNNERS}
    raise NotStarted(why, reason="invalid_variable", details=details)


def _served_on_temporal(carried: Sequence[Carried], max_jobs: int) -> None:
    """Serves the Temporal runner, told by its variables alone, until a signal stops the worker.

    Raises:
        NotStarted: As `invalid_variable`, where Temporal's library is not installed, and as
            `kinegraph.sdk.temporal.serve` raises it.
        ImportError: Where the library is found and does not load: a module that it needs, or a
            part of it, is missing, as a `ModuleNotFoundError`, or cannot be loaded, as one built
            for another machine; each as Python says it.

    """
    try:
        from kinegraph.sdk.temporal import serve  # noqa: PLC0415 -- it loads Temporal's library, which only a worker told `temporal` needs and which may not be installed
    except ModuleNotFoundError as missing:
        if missing.name != "temporalio":
            raise
        why = (
            f"{_RUNNER_KIND} is `temporal`, and Temporal's library is not installed: write "
            "`kinegraph[temporal]` in place of `kinegraph` in the file that names the project's "
            "dependencies, such as `pyproject.toml`, and install them again"
        )
        expected = "`local`, or `temporal` where `kinegraph[temporal]` is installed"
        details = {"variable": _RUNNER_KIND, "expected": expected}
        raise NotStarted(why, reason="invalid_variable", details=details) from missing
    serve(carried, max_jobs, named=None)
