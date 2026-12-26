# SPDX-License-Identifier: Apache-2.0
"""A client of the runs of one space: it starts a run by name, reads its record, and waits on it.

A client is told its server, its space and its credential as a worker is (`kinegraph.server`). It
holds the credential's source: the credential's own text, for `KINEGRAPH_CREDENTIAL`, and the
file's name, for `KINEGRAPH_CREDENTIAL_FILE`. It reads the source again for each call, so that a
credential that a file holds by then is presented at the next. Each call is asynchronous, and a
caller that wants it to end sooner cancels it, as any `await` is cancelled.

Laws:
- an argument that the call's model refuses raises pydantic's `ValidationError`, and nothing is
  sent;
- a refused call raises the exception of its reason, or of its class where the client knows none
  (`kinegraph.client.refusals`), and a reply is read past what its model does not know (API §9);
- a call is asked again with the bytes of its first try (API §8): a `read`, and each read of a
  `wait`, after no reply or a problem of the class `transient`; a `start` so only where it
  carries a key, since a start sent again with its key gets the same run (starts §3), and one
  with none would make another;
- any call is asked once more, at once, after a problem of the class `unauthenticated`, whenever
  that problem comes, with its credential read again, and that try is asked whatever the asking
  seconds say: a request that the check of its credential refuses was not done, and one made
  after it is judged as though it had not been made (API §8); the second try differs from the
  first only where a file holds another credential by then;
- a call is asked again only within its asking seconds, as `kinegraph.server.ASKING_SECONDS`
  says, waiting as `kinegraph.server.waited` says; in a `wait`, each read has its own;
- `wait` is made of held reads (API §6): once a whole read, then each read the update after the
  number held, held for as long as `read` takes, until a reply shows that the run has ended, by
  its `ended_at` (record §2, §3), whatever its status; then the record is read whole once more,
  and given.
"""

import asyncio
import os

from pydantic import JsonValue

from kinegraph import server
from kinegraph.client.refusals import raised
from kinegraph.formats.describe import Context
from kinegraph.formats.model import bounds
from kinegraph.formats.problem import Class
from kinegraph.formats.runs.read import Read, Record
from kinegraph.formats.runs.start import Start, Started
from kinegraph.server import Answered, ReplyT, Server, waited, written

# How long each read of a `wait` asks the server to hold it, in seconds: the most that `Read` takes
# (API §6).
_HOLD_SECONDS = bounds(Read, "wait_seconds")[1]


class Runs:
    """A client of the runs of one space, at the server that it is told of."""

    def __init__(self, told: Server) -> None:
        """Makes the client of the server and the space given."""
        self._told = told

    @classmethod
    def told(cls, server: str | None = None, space: str | None = None) -> "Runs":
        """Returns the client that the code and the variables tell of, as a worker is told.

        `server` and `space` win over `KINEGRAPH_SERVER` and `KINEGRAPH_SPACE`; the credential is
        `KINEGRAPH_CREDENTIAL`'s, or the file's that `KINEGRAPH_CREDENTIAL_FILE` names, or none.

        Raises:
            NotStarted: Where what it is told would refuse a leaf of the command line.

        """
        return cls(Server.told(server, space, os.environ, "client"))

    async def start(
        self,
        workflow: str,
        *,
        event: dict[str, JsonValue] | None = None,
        key: str | None = None,
        labels: dict[str, str] | None = None,
        trigger: str | None = None,
    ) -> Started:
        """Starts a run of the workflow by name, and returns whether it made one, and its id.

        A start sent again with its key answers `duplicate`, with the run that its key names
        (starts §3).

        Raises:
            ValidationError: Where the start's model refuses an argument, before anything is
                sent; it is pydantic's, a `ValueError`.
            Refusal: The exception of what the start met, as the laws of the module say.

        """
        body = Start(workflow=workflow, event=event, key=key, labels=labels, trigger=trigger)
        return await self._called("start", written(body), Started, again=key is not None)

    async def read(self, run: str, *, after: int | None = None, wait_seconds: int = 0) -> Record:
        """Returns the record of a run, or, after a number, the update after it (record §7).

        `wait_seconds`, from 0 to 60, is how long the server holds the read until the record's
        number is greater than `after`, and is given only with it (API §6).

        Raises:
            ValidationError: Where the read's model refuses an argument, before anything is
                sent; it is pydantic's, a `ValueError`.
            Refusal: The exception of what the read met, as the laws of the module say.

        """
        body = Read(run=run, after=after, wait_seconds=wait_seconds or None)
        content = written(body)
        return await self._called("read", content, Record, again=True, hold=wait_seconds)

    async def wait(self, run: str) -> Record:
        """Returns the record of a run as read after the run ended, whole.

        It follows the run by held reads until a reply shows its `ended_at`, and then reads the
        record whole once more. Behind something that ends a request sooner than `read` holds it,
        a held read meets `server_unreachable` each time, and `wait` raises it once that read's
        asking seconds have passed.

        Raises:
            ValidationError: Where the read's model refuses the run's id, as one that is no
                text, before anything is sent; it is pydantic's, a `ValueError`.
            Refusal: The exception of what a read met, as the laws of the module say.

        """
        record = await self.read(run)
        while not _ended(record):
            record = await self.read(run, after=record.number, wait_seconds=_HOLD_SECONDS)
        return await self.read(run)

    async def _called(
        self,
        name: str,
        content: bytes,
        reply: type[ReplyT],
        *,
        again: bool,
        hold: int = 0,
    ) -> ReplyT:
        """Returns the reply to a call, asked again with the same bytes where the laws say.

        Raises:
            Refusal: The exception of the refusal that the call last met.

        """
        loop = asyncio.get_running_loop()
        first: float | None = None
        refusals = 0
        read_again = True
        while True:
            outcome = await self._told.call(Context.runs, name, content, reply, wait_seconds=hold)
            if isinstance(outcome, Answered):
                return outcome.reply
            if first is None:
                first = loop.time()
            if outcome.code is Class.unauthenticated and read_again:
                read_again = False
                continue
            wait = waited(outcome, refusals)
            asked_again = again and outcome.code is Class.transient
            if not asked_again or loop.time() + wait - first >= server.ASKING_SECONDS:
                raise raised(outcome)
            refusals += 1
            await asyncio.sleep(wait)


def _ended(record: Record) -> bool:
    """Returns whether a record or an update shows that its run has ended, by its `ended_at`."""
    return record.run is not None and "ended_at" in record.run.model_fields_set
