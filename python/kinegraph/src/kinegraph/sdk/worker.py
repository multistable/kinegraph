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
import itertools
import os
import sys
from collections.abc import Sequence

from kinegraph.formats.graphs import manifest
from kinegraph.sdk.serving import FEWEST_JOBS, MOST_JOBS, Carried, NotServed, Serving
from kinegraph.server import NotStarted, Server

__all__ = ["NotServed", "Worker"]


class Worker:
    """The kinds that one program carries, and how it is run.

    A program makes one of its kinds' handlers, each an `Effect`, and calls `run()`:

        Worker([refund, fee]).run()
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
        It finds its jobs' secrets under the folder that `KINEGRAPH_SECRETS` names, read once here,
        a relative path from the folder that it runs in now, and judged at each attempt that reads
        a secret; none is named where the variable is unset or empty (worker §2).

        Raises:
            NotStarted: Where it carries no kind, or `max_jobs` is not within the bounds that
                `Take` states for it, each as `invalid_argument`, or where what the worker is
                told would refuse a leaf of the command line.
            NotServed: Where the server refused a `take` in a way that asking again does not
                mend; a job not in form, or a `take` reply that holds a job that this build cannot
                read, is a reply that is not read. What a `beat` or a `settle` meets ends its
                attempt alone.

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
            why = "the worker carries no kind: give it one kind at least"
            details = {"argument": "handlers", "expected": "one kind at least"}
            raise NotStarted(why, reason="invalid_argument", details=details)
        if not FEWEST_JOBS <= self._max_jobs <= MOST_JOBS:
            expected = f"a whole number from {FEWEST_JOBS} to {MOST_JOBS}"
            why = f"`max_jobs` is {self._max_jobs}: name {expected}"
            details = {"argument": "max_jobs", "expected": expected}
            raise NotStarted(why, reason="invalid_argument", details=details)
        told = Server.told(self._server, self._space, os.environ)
        asyncio.run(Serving(told, carried, self._max_jobs).served())


def _carried(handlers: Sequence[Carried]) -> list[Carried]:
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
