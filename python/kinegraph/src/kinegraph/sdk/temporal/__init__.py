# SPDX-License-Identifier: Apache-2.0
"""A worker for the Temporal runner: the kinds that a program carries, from Temporal's queues.

A program whose code names what it is told of Temporal carries its kinds in one `Worker` of this
package, and calls `run()`: it serves the Temporal runner, whatever `KINEGRAPH_RUNNER_KIND` holds,
which it does not read. A `kinegraph.Worker` that is told `temporal` is served here too, by `serve`,
and is told Temporal by the variables alone. Started with `--manifests` as its last argument, it
writes the same lock file and ends (manifest §5). Otherwise it is a worker for the Temporal runner
(worker §5): it is told Temporal as `kinegraph.sdk.temporal.told` says, reaches it as
`kinegraph.sdk.temporal.connect` says, asks on the queue of each namespace of its kinds, and does
each job that Temporal's library hands it as `kinegraph.sdk.temporal.activity` says. It is built
with Temporal's library, which the extra `kinegraph[temporal]` installs; the rest of the package
needs none of it, and loads this package only where a `kinegraph.Worker` is told `temporal`.

Laws:
- one `run` is one attempt of Temporal's, and a kind's code is the same as over HTTP: what it is
  handed and what it gives back are the same, field for field (worker §5);
- it names to Temporal's library one type for each kind and version that it carries, as a node
  writes the kind, and none that takes any type: Temporal's library fails at once a job of any
  other type, as an application failure of the type `NotFoundError`, which the runner settles as
  `attempt.no_worker` (temporal §5);
- where Temporal's library cannot make a connection the worker tries again, as a server does, until
  Temporal is reached or the worker is stopped (worker §5);
- any other error of the library's, as of an address of which it can write no URL, and an error of
  Temporal's worker, once Temporal is reached, end `run()` as they came;
- on each of its queues it holds at most `max_jobs` attempts at once, and one where the code names
  none (worker §5);
- a job that it cannot read is said in its log, given nothing back and sent no heartbeat, and the
  worker goes on: its attempt ends as one that nobody settles ends, lost or past its deadline
  (worker §4, temporal §5);
- the heartbeat of an attempt is sent at the pace at which a worker over HTTP beats;
- a stopped worker that has not reached Temporal ends at once, and `run()` returns;
- a stopped worker that has reached it cancels the work of its attempts, waits for Temporal's
  workers to end for five seconds at most, and gives nothing back for any attempt, as a worker
  that dies gives nothing back; the work of a job that Temporal hands out as the stop comes is
  begun, and cancelled at once;
- a cancel of Temporal's own, asked for or of an attempt that Temporal has already ended, ends
  the work and settles nothing, and is answered as Temporal's library answers it, which changes
  nothing of the attempt (temporal §5);
- work that ends cancelled where nobody asked for it fails its attempt as `attempt.crashed`
  (errors §3.1), as over HTTP;
- each attempt finds its secrets under the folder that `KINEGRAPH_SECRETS` named at the start,
  and each of their values, where it stands as it was given, is withheld from what crosses
  (worker §2);
- what Temporal's library writes in its log of a failure is the attempt's run, node and tag's
  SHA-256 alone (security §4).

Temporal's library validates nothing of what crosses: the runner alone does (temporal §5).
"""

try:
    import temporalio.worker
except ModuleNotFoundError as missing:
    if missing.name == "temporalio":
        why = "`kinegraph.sdk.temporal` needs Temporal's library: install `kinegraph[temporal]`."
        raise ModuleNotFoundError(why, name=missing.name) from missing
    raise

import asyncio
import logging
import os
import signal
from collections.abc import Sequence
from typing import Unpack

from kinegraph.sdk.carried import Carried, judged, secrets
from kinegraph.sdk.temporal.activity import carrying, options
from kinegraph.sdk.temporal.connect import reached
from kinegraph.sdk.temporal.told import Named, Told

__all__ = ["Worker"]

# What the worker says where Temporal's library does not end a stopped worker of its own.
_LOG = logging.getLogger(__name__)

_ENDS_WITHIN = 5.0
"""How long a stopped worker waits for Temporal's workers to end, in seconds: one limit for all.

A Temporal that answers ends a stopped worker's polls well within this. One that is away may never,
since its library then asks again with no limit. A program that `kinegraph dev` stops is given ten
seconds, and the worker ends by itself in less, but not where work goes on past its cancels: this
worker waits for it, however long it takes, where the Rust worker drops it. The limit's twin in Rust
is `ENDS_WITHIN` of `crates/sdk/sdk-temporal/src/library.rs`.
"""


class Worker:
    """The kinds that one program carries, and how it is run for the Temporal runner.

    A program makes one of its kinds' handlers, each an `Effect`, and calls `run()`:

        Worker([refund, fee], address="127.0.0.1:7233").run()
    """

    def __init__(
        self, handlers: Sequence[Carried], *, max_jobs: int = 1, **named: Unpack[Named]
    ) -> None:
        """Holds the kinds, what the code names of what the worker is told, and its slots.

        `address`, `temporal_namespace`, `tls`, `ca` and `api_key_file` win over their variables
        of settings §2. `queues` maps a namespace of kinds to the name of its queue, where it is
        not the namespace's own, `{space}` in it standing for the space's name; a namespace that
        the worker does not carry says nothing. `space` wins over `KINEGRAPH_SPACE`, and either is
        read only where a queue's name holds `{space}`. `max_jobs` is how many attempts the
        worker holds at once on each of its queues.
        """
        self._handlers = handlers
        self._named = named
        self._max_jobs = max_jobs

    def run(self) -> None:
        """Writes the kinds' lock file, or serves the Temporal runner until a signal stops it.

        Where Temporal cannot be reached, it says so in its log and tries again, until it is
        reached or a signal stops the worker, and then it returns.

        Stopped once Temporal is reached, it cancels the work in hand, and waits for Temporal's
        workers to end for five seconds at most. Where one has not ended by then, as where
        Temporal is away, it says so in its log and cancels once more the work that goes on. It
        returns once that work has ended, and once Temporal's library has sent, or given up, the
        heartbeat that it may be sending for its attempt. After it has returned, the polls that
        Temporal's library left open go on, until Temporal answers them or the program ends: each
        may then take one job more, which is given no work, and whose attempt ends as one that
        nobody settles ends (worker §4). So let the program end with the serving.

        Raises:
            SystemExit: Where two handlers are of one kind and version, before anything else,
                with the reason; or, after `--manifests`, with status 0.
            NotStarted: Where it carries no kind, or `max_jobs` is not within the bounds that
                a `take` asks for, or what it is told would refuse a server of the Temporal
                runner (settings §4), or a queue's name needs a space and it is told none or
                no space's name.
            RuntimeError: Where Temporal's library, once connected, refuses the worker or ends
                it, as where Temporal holds no Temporal namespace of the name told, as that
                library raises it, with its own message.
            ValueError: Where Temporal's library can write no URL of the address told, as that
                library raises it, with its own message.

        """
        carried = judged(self._handlers, self._max_jobs)
        serve(carried, self._max_jobs, self._named)


def serve(carried: Sequence[Carried], max_jobs: int, named: Named | None) -> None:
    """Serves the Temporal runner with kinds that are judged, until a signal stops the worker.

    `carried` and `max_jobs` are those that `kinegraph.sdk.carried.judged` let through, and `named`
    is what the code names of what the worker is told, or none where it can name nothing, as that of
    a `kinegraph.Worker`. It raises what `Worker.run` raises once its kinds are judged.
    """
    namespaces = {handler.kind.partition(".")[0] for handler in carried}
    told = Told.read(named, namespaces, os.environ)
    asyncio.run(_served(told, carried, max_jobs))


async def _served(told: Told, carried: Sequence[Carried], max_jobs: int) -> None:
    """Reaches Temporal, and serves each queue until a signal stops it or a worker of one ends.

    A signal that comes before Temporal is reached ends it with no worker of Temporal's made. One
    that comes after, or the end of one queue's worker, shuts each of Temporal's workers down,
    which cancels the work of its attempts at once, and waits for all to end, for five seconds at
    most. The first error of those that have ended by then is raised as it came: that of a shutdown
    before that of a run, and each in the order of the queues. What has not ended is cancelled as
    the event loop is closed.
    """
    activities = carrying(carried, secrets())
    workers: list[temporalio.worker.Worker] = []
    running: list[asyncio.Task[None]] = []
    loop = asyncio.get_running_loop()
    stopped = asyncio.Event()
    for stop in (signal.SIGINT, signal.SIGTERM):
        loop.add_signal_handler(stop, stopped.set)
    stopping = asyncio.create_task(stopped.wait())
    try:
        client = await reached(told, stopping)
        if client is not None:
            workers = [
                temporalio.worker.Worker(client, **options(queue, activities, max_jobs))
                for queue in told.queues
            ]
            running = [asyncio.create_task(worker.run()) for worker in workers]
            await asyncio.wait({*running, stopping}, return_when=asyncio.FIRST_COMPLETED)
    finally:
        for stop in (signal.SIGINT, signal.SIGTERM):
            loop.remove_signal_handler(stop)
        stopping.cancel()
        errors = await _shut_down(workers, running)
    if errors:
        raise errors[0]


async def _shut_down(
    workers: Sequence[temporalio.worker.Worker], running: Sequence[asyncio.Task[None]]
) -> list[BaseException]:
    """Shuts each of Temporal's workers down, and waits for all to end, or for five seconds.

    `running` holds each worker's own `run`. Returns every error of what has ended, those of the
    shutdowns first: asyncio writes to the log of each that nobody reads. Where one has not ended in
    that time, it is said and left as it is. With no worker there is nothing to wait for.
    """
    if not workers:
        return []
    shutting = [asyncio.create_task(worker.shutdown()) for worker in workers]
    _, left = await asyncio.wait({*shutting, *running}, timeout=_ENDS_WITHIN)
    if left:
        _LOG.warning(
            "Temporal's worker did not end within %d s of the worker's stop: it is waited for no "
            "longer",
            _ENDS_WITHIN,
        )
    over = [each for each in (*shutting, *running) if each.done()]
    ends = await asyncio.gather(*over, return_exceptions=True)
    return [end for end in ends if isinstance(end, BaseException)]
