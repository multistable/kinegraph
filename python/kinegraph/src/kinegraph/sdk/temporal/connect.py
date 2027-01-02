# SPDX-License-Identifier: Apache-2.0
"""How a worker for the Temporal runner reaches Temporal: one try after another, until one does.

It tries as a server of the Temporal runner tries (temporal §1, worker §5).

Laws:
- each try reads the file of certificates and the file of the API key again, where they are told,
  and hands over what it read then: a file that cannot be read, or a file of the API key that
  holds no key that a request can carry, is a try that has not reached Temporal, and nothing is
  connected;
- the key is what its file holds without the line endings at its end, and nothing else is taken
  off or judged but that a request's header may hold it;
- a connection that Temporal's library cannot make, which it raises as `RuntimeError`, is a try
  that has not reached Temporal;
- the name that the address holds is looked up here too, beside the connecting, so that a resolver
  that is slow to answer takes its time once: where the library cannot connect and the name is not
  found, the worker says so. Of any other cause it says that no connection was made: the library
  raises them all alike, with its text alone to tell them apart, which nothing here is judged by;
- a try ends at its limit, whole: one whose connecting has not ended after `TRY_LIMIT` is given up,
  its connecting is cancelled, and it is a try that has not reached Temporal;
- a try that has not reached Temporal is tried again, after a wait of one second that doubles after
  each try up to a minute;
- any other error of the library's, as of an address of which it can write no URL, is raised as it
  came, and is not tried again;
- each try that has not reached Temporal is said at warning in fixed words, which hold no path, no
  address, nothing of what a file holds and no text of the system's or of Temporal's library
  (security §4);
- a stop ends it at once, in a try or in a wait.
"""

import asyncio
import contextlib
import ipaddress
import logging
import socket
import threading
from datetime import timedelta
from enum import Enum
from pathlib import Path

import temporalio.client
from temporalio.service import TLSConfig

from kinegraph.sdk.temporal.activity import RAW
from kinegraph.sdk.temporal.told import Told

# What the worker says of a try that has not reached Temporal.
_LOG = logging.getLogger(__name__)

FIRST_TRY_AGAIN = 1.0
"""The wait after the first try, in seconds, which doubles after each try up to `MOST_APART`."""

MOST_APART = 60.0
"""The longest wait between two tries, in seconds."""

TRY_LIMIT = timedelta(seconds=10)
"""The longest that one try takes to connect, whole.

A try against an address that answers nothing ends so. Temporal's library is given it too, for the
opening of its socket, which is all that the library bounds by it.
"""


class Unreached(Enum):
    """Why a try has not reached Temporal, each with the words that the worker's line says."""

    CERTIFICATES_UNREAD = "the CA's file cannot be read"
    KEY_UNREAD = "the API key's file cannot be read"
    NO_TEXT = "the API key's file holds no text"
    NO_HEADER = "the API key is no text that a request's header may hold"
    NAME_NOT_FOUND = "its name is not found"
    NOT_CONNECTED = "no connection was made"


async def reached(told: Told, stopping: asyncio.Task[object]) -> temporalio.client.Client | None:
    """Returns a client of Temporal once a try connects, or none once the worker is stopped.

    `stopping` ends where the worker is stopped, and what is being tried or waited for is then
    cancelled.

    Raises:
        ValueError: Where Temporal's library can write no URL of the address, as it raises it.

    """
    connecting = asyncio.create_task(_connected(told))
    await asyncio.wait({connecting, stopping}, return_when=asyncio.FIRST_COMPLETED)
    if not stopping.done():
        return connecting.result()
    connecting.cancel()
    await asyncio.gather(connecting, return_exceptions=True)
    return None


async def _connected(told: Told) -> temporalio.client.Client:
    """Returns a client of Temporal once a try connects, however many tries that takes."""
    wait = FIRST_TRY_AGAIN
    while True:
        met = await _tried(told)
        if not isinstance(met, Unreached):
            return met
        _LOG.warning(
            "Temporal is not reached: %s; it is tried again in %d s", met.value, round(wait)
        )
        await asyncio.sleep(wait)
        wait = tried_again_after(wait)


def tried_again_after(wait: float) -> float:
    """Returns the wait after a try that followed a wait: twice as long, up to `MOST_APART`."""
    return min(wait * 2, MOST_APART)


async def _tried(told: Told) -> temporalio.client.Client | Unreached:
    """Tries once, with what the files that are told hold as it starts.

    The connecting ends where Temporal's library connects, where it raises, and at `TRY_LIMIT` at
    the latest, which cancels it: the try has then not reached Temporal. A stop cancels it too, and
    that cancel is raised as it comes, also once the limit has passed. The library raises
    `RuntimeError` for a connection that it cannot make. Its text may hold the address, so it is
    not said. The address's name is waited for only then, and within the same limit.
    """
    tls: bool | TLSConfig = told.tls
    if told.ca is not None:
        certificates = _read(told.ca)
        if certificates is None:
            return Unreached.CERTIFICATES_UNREAD
        tls = TLSConfig(server_root_ca_cert=certificates)
    key = None
    if told.api_key_file is not None:
        held = _read(told.api_key_file)
        key = Unreached.KEY_UNREAD if held is None else keyed(held)
        if isinstance(key, Unreached):
            return key
    try:
        async with asyncio.timeout(TRY_LIMIT.total_seconds()):
            found = _found(told.address)
            try:
                return await temporalio.client.Client.connect(
                    told.address,
                    namespace=told.temporal_namespace,
                    api_key=key,
                    tls=tls,
                    connect_timeout=TRY_LIMIT,
                    data_converter=RAW,
                )
            except RuntimeError:
                return Unreached.NOT_CONNECTED if await found else Unreached.NAME_NOT_FOUND
    except TimeoutError:
        return Unreached.NOT_CONNECTED


def _found(address: str) -> asyncio.Future[bool]:
    """Looks up the name that Temporal's address holds, and gives whether it is found.

    An address of IPv4 or IPv6 holds no name, and nothing is asked of one: it is found. A name is
    looked up in a thread that the program does not wait for as it ends: one of the event loop's
    own would hold a stopped worker until the resolver has answered.
    """
    loop = asyncio.get_running_loop()
    found: asyncio.Future[bool] = loop.create_future()
    host = address.rpartition(":")[0].strip("[]")

    def given(answer: bool) -> None:  # noqa: FBT001 -- the event loop hands it on by its place
        if not found.done():
            found.set_result(answer)

    def looked_up() -> None:
        try:
            answer = bool(socket.getaddrinfo(host, None))
        except OSError:
            answer = False
        # The event loop is closed where the worker has ended before the resolver has answered.
        with contextlib.suppress(RuntimeError):
            loop.call_soon_threadsafe(given, answer)

    try:
        ipaddress.ip_address(host)
    except ValueError:
        threading.Thread(target=looked_up, daemon=True).start()
    else:
        found.set_result(True)
    return found


def _read(path: Path) -> bytes | None:
    """Returns what a file holds, or none where it cannot be read."""
    try:
        return path.read_bytes()
    except OSError:
        return None


def keyed(held: bytes) -> str | Unreached:
    r"""Returns the API key that its file's bytes hold, or why no request can carry it.

    The key is the bytes without every `\n` and `\r` at their end. A request's header may hold a
    visible character of ASCII, a space and a tab: Temporal's library would drop a key with any
    other, and ask with none.
    """
    key = held.rstrip(b"\r\n")
    if not key:
        return Unreached.NO_TEXT
    if not all(byte == ord("\t") or ord(" ") <= byte <= ord("~") for byte in key):
        return Unreached.NO_HEADER
    return key.decode("ascii")
