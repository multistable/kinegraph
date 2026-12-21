# SPDX-License-Identifier: Apache-2.0
"""How a worker reaches its server: what it is told, and each call that it makes there.

A worker is told its server, its space and its credential as a leaf of the command line is (worker
§5, command line §6). What the code that starts it names wins over a variable, which is then not
read, and the credential comes from its variable or its file alone. What it is told is judged where
it starts, and a worker that a leaf's refusal would stop does not start: `NotStarted` says why, by
the command line's own reason (command line §5).

A call is a `POST` of one JSON body at the call's address (API §1), with the credential in the
`Authorization` header and no `Origin` header (API §3). It is answered with the call's reply, or
with a refusal as a leaf says one: a server's problem whole, or the program's own reason where no
problem came (command line §5). What to do with a refusal is the caller's to say, by its class.

Laws:
- the credential is read again for each call, and where what is read would refuse a leaf, the one
  read last is presented, and never none (worker §5);
- an `https://` server is verified against this machine's certificates by the standard library's
  default context, and nothing is asked of one that does not pass;
- a reply is waited for 60 seconds beyond the time for which the call asks the server to hold it
  (command line §6).
"""

import asyncio
import contextlib
import http.client
import io
import re
import ssl
import unicodedata
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import Generic, Literal, TypeVar
from urllib.parse import SplitResult, quote, urlsplit

from pydantic import JsonValue, ValidationError

from kinegraph.model import Model
from kinegraph.problem import Class, Problem

# Where a server in development listens, and so where a worker that is told none asks.
_DEVELOPMENT = "http://127.0.0.1:5463"

# How long a reply is waited for, in seconds, beyond the time that the call asks the server to hold
# it (command line §6).
_REPLY_SECONDS = 60.0

# The longest credential that a server reads, in bytes (principals §2).
_CREDENTIAL_BYTES = 8 * 1024

# What something in front of a server answers, with no problem, where the server cannot be reached
# for now (command line §5, `server_unreachable`).
_IN_FRONT = frozenset({429, 502, 503, 504})

# How an address is written, said in each refusal of one.
_ADDRESS = (
    "`http://` or `https://`, a host, and a port where it is not the scheme's own, such as "
    f"`{_DEVELOPMENT}`"
)

Unstarted = Literal["invalid_variable", "invalid_argument", "no_space", "credential_unusable"]
"""Why a worker does not start: the command line's reason for what refuses a leaf."""

Context = Literal["runs", "releases", "intake", "access"]
"""The contexts that take a call (API §1)."""

ReplyT = TypeVar("ReplyT", bound=Model)


class NotStarted(Exception):  # noqa: N818 -- named as the package names a refusal, `NotAnEffect`
    """A worker is not started, as what it is told would refuse a leaf of the command line.

    `reason` is the command line's reason (command line §5), and the message says which variable,
    or what the code names, is wrong, and what to set.
    """

    def __init__(self, why: str, *, reason: Unstarted) -> None:
        """Makes the refusal of a start, with what is wrong and what to set, for its reason."""
        super().__init__(why)
        self.reason: Unstarted = reason


@dataclass(frozen=True)
class Answered(Generic[ReplyT]):
    """A call that the server answered with the call's reply."""

    reply: ReplyT


@dataclass(frozen=True)
class Refused:
    """A call that was refused, or may not have been done, as a leaf's refusal says it.

    A server's problem is carried whole: its `code`, its `reason`, its `title` as the message, its
    `details` and its `fix`. Where no problem came, the reason is the program's own: `transient`'s
    `server_unreachable`, `refused`'s `server_unverified` or `generic`'s `reply_unread` (command
    line §5).
    """

    code: Class
    """The refusal's class, which says what the caller may do."""
    reason: str
    """The fixed name of why."""
    message: str
    """The reason's sentence, which is the same each time."""
    details: Mapping[str, JsonValue]
    """What this refusal says beyond its reason, under the keys that the reason states."""
    fix: str
    """What to do next, the same each time for a reason."""
    retry_after_seconds: int | None = field(default=None)
    """The wait that the reply's `Retry-After` header gives in seconds, where it gives one."""


class _UnusableError(Exception):
    """What was read is no credential, for the reason that the message says."""


class _NoReplyError(Exception):
    """The connection ended before a whole reply came."""


class _UnreadError(Exception):
    """What came back is no reply of HTTP, with its status where it gave one."""

    def __init__(self, status: int | None) -> None:
        """Makes the failure, with the reply's status where it gave one."""
        super().__init__(status)
        self.status = status


class Server:
    """The server that a worker asks, in its one space, with the credential that it presents."""

    def __init__(self, address: SplitResult, space: str, credential: str | Path | None) -> None:
        """Makes the way to a server at its address, judged, with the credential's source.

        The source is the text that `KINEGRAPH_CREDENTIAL` holds, or the file that
        `KINEGRAPH_CREDENTIAL_FILE` names, or nothing, and `Server.told` judges it first.
        """
        self.address = address.geturl()
        self.space = space
        self._host = address.hostname or ""
        self._port = address.port or (443 if address.scheme == "https" else 80)
        self._netloc = address.netloc
        self._tls = ssl.create_default_context() if address.scheme == "https" else None
        self._source = credential
        self._last = None if credential is None else _credential(credential)

    @classmethod
    def told(cls, server: str | None, space: str | None, environ: Mapping[str, str]) -> "Server":
        """Returns the server that a worker is told of, or refuses its start as a leaf is refused.

        `server` and `space` are what the code that starts the worker names, and `environ` its
        variables. A refusal is the first of the command line's order that holds:
        `invalid_variable`, `invalid_argument`, `no_space` and `credential_unusable`.
        """
        variable = environ.get("KINEGRAPH_SERVER") or None
        if server is None and variable is not None and _address(variable) is None:
            why = f"KINEGRAPH_SERVER holds no server's address: set it to {_ADDRESS}, or unset it"
            raise NotStarted(why, reason="invalid_variable")
        given = environ.get("KINEGRAPH_CREDENTIAL")
        named = environ.get("KINEGRAPH_CREDENTIAL_FILE")
        if given is not None and named is not None:
            why = (
                "KINEGRAPH_CREDENTIAL and KINEGRAPH_CREDENTIAL_FILE are both set: unset one, and "
                "keep either the credential or the file that holds it"
            )
            raise NotStarted(why, reason="invalid_variable")
        address = _address(server if server is not None else variable or _DEVELOPMENT)
        if address is None:
            why = f"the server that the code names is no server's address: name {_ADDRESS}"
            raise NotStarted(why, reason="invalid_argument")
        space = space if space is not None else environ.get("KINEGRAPH_SPACE")
        if not space:
            why = (
                "no space is named: set KINEGRAPH_SPACE to the space whose jobs the worker takes, "
                "or name it where the worker is made"
            )
            raise NotStarted(why, reason="no_space")
        source = given if named is None else Path(named)
        try:
            return cls(address, space, source)
        except _UnusableError as error:
            if isinstance(source, Path):
                what = "the file that KINEGRAPH_CREDENTIAL_FILE names"
                fix = "set KINEGRAPH_CREDENTIAL_FILE to a file that holds the credential alone"
            else:
                what, fix = "KINEGRAPH_CREDENTIAL", "set it to the credential alone"
            why = f"{what} {error}: {fix}"
            raise NotStarted(why, reason="credential_unusable") from error

    def credential(self) -> str | None:
        """Returns the credential to present: read again, or the one read last where it is none."""
        if self._source is None:
            return None
        with contextlib.suppress(_UnusableError):
            self._last = _credential(self._source)
        return self._last

    async def call(
        self,
        context: Context,
        name: str,
        body: Model,
        reply: type[ReplyT],
        *,
        hold_seconds: int = 0,
    ) -> Answered[ReplyT] | Refused:
        """Returns what the server answers to one call: the call's reply, or the refusal.

        `hold_seconds` is how long the call asks the server to hold it (API §6), beyond which a
        reply is waited for 60 seconds.
        """
        path = f"/v1/spaces/{quote(self.space, safe='')}/{context}/{name}"
        exchanged = await self._exchanged(path, body.written().encode(), hold_seconds)
        if isinstance(exchanged, Refused):
            return exchanged
        status, headers, given = exchanged
        if status == http.HTTPStatus.OK:
            try:
                return Answered(reply.model_validate_json(given))
            except ValidationError:
                return self._unread(status)
        wait = _retry_after(headers)
        try:
            problem = Problem.model_validate_json(given)
        except ValidationError:
            if status in _IN_FRONT:
                return self._unreachable(f"status {status}, with no problem", wait)
            return self._unread(status)
        return Refused(
            code=problem.code,
            reason=problem.reason,
            message=problem.title,
            details=problem.details,
            fix=problem.fix,
            retry_after_seconds=wait,
        )

    async def _exchanged(
        self, path: str, content: bytes, hold_seconds: int
    ) -> tuple[int, http.client.HTTPMessage, bytes] | Refused:
        """Returns the reply's status, headers and body, or the refusal where no reply came."""
        patience = hold_seconds + _REPLY_SECONDS
        try:
            async with asyncio.timeout(patience):
                return await self._exchange(path, content)
        except ssl.SSLCertVerificationError:
            return self._unverified()
        except TimeoutError:
            return self._unreachable(f"no reply came within {patience:g} seconds")
        except (OSError, asyncio.IncompleteReadError, _NoReplyError) as error:
            return self._unreachable(f"the connection failed: {error}")
        except _UnreadError as error:
            return self._unread(error.status)

    async def _exchange(
        self, path: str, content: bytes
    ) -> tuple[int, http.client.HTTPMessage, bytes]:
        """Sends one request and returns the reply's status, headers and body."""
        reader, writer = await asyncio.open_connection(self._host, self._port, ssl=self._tls)
        try:
            lines = [
                f"POST {path} HTTP/1.1",
                f"Host: {self._netloc}",
                "Content-Type: application/json",
                "Accept: application/json, application/problem+json",
                f"Content-Length: {len(content)}",
                "Connection: close",
            ]
            credential = self.credential()
            if credential is not None:
                lines.append(f"Authorization: Bearer {credential}")
            writer.write(("\r\n".join(lines) + "\r\n\r\n").encode() + content)
            await writer.drain()
            return await _received(reader)
        finally:
            writer.close()
            with contextlib.suppress(OSError):
                await writer.wait_closed()

    def _unreachable(self, why: str, wait: int | None = None) -> Refused:
        """Returns the refusal of a call to which no reply came."""
        return Refused(
            code=Class.transient,
            reason="server_unreachable",
            message="No reply came from the server.",
            details={"server": self.address, "why": why},
            fix="Make the same request again once the server answers.",
            retry_after_seconds=wait,
        )

    def _unverified(self) -> Refused:
        """Returns the refusal of a call to a server whose certificate is not verified."""
        return Refused(
            code=Class.refused,
            reason="server_unverified",
            message="The server's certificate is not verified by this machine's certificates.",
            details={"server": self.address},
            fix=(
                "Where Python finds none of the system's certificates, set SSL_CERT_FILE to a "
                "file that holds those that verify the server."
            ),
        )

    def _unread(self, status: int | None) -> Refused:
        """Returns the refusal of a reply that is neither the call's nor a problem."""
        return Refused(
            code=Class.generic,
            reason="reply_unread",
            message="The server's reply is neither what the call answers nor a problem.",
            details={} if status is None else {"status": status},
            fix="Ask whoever runs the server, or what stands in front of it, why it answers so.",
        )


def _address(text: str) -> SplitResult | None:
    """Returns a server's address, or None where the text is none (command line §6).

    An address is `http://` or `https://`, a host, and a port, and nothing else: no user, no path
    but `/`, no query and no fragment.
    """
    try:
        address = urlsplit(text)
        _ = address.port
    except ValueError:
        return None
    host = address.hostname or ""
    # A host with a colon is an IPv6 address, which the parse takes only in brackets, and checks.
    named = ":" in host or re.fullmatch(r"[a-z0-9]([a-z0-9.-]*[a-z0-9])?", host) is not None
    if (
        address.scheme not in {"http", "https"}
        or not named
        or address.username is not None
        or address.path not in {"", "/"}
        or address.query
        or address.fragment
    ):
        return None
    return address


def _credential(source: str | Path) -> str:
    """Returns the credential that a variable or a file holds, or refuses what is none.

    The white space around it is left out. What is left is no credential where it is empty, longer
    than 8 KiB, or holds white space inside or a control character (command line §5).
    """
    if isinstance(source, Path):
        try:
            text = source.read_text(encoding="utf-8")
        except OSError as error:
            why = f"cannot be read: {error.strerror or error}"
            raise _UnusableError(why) from error
        except UnicodeDecodeError as error:
            why = "holds text that is not UTF-8"
            raise _UnusableError(why) from error
    else:
        text = source
    credential = text.strip()
    if not credential:
        why = "holds no credential: it is empty"
        raise _UnusableError(why)
    if len(credential.encode()) > _CREDENTIAL_BYTES:
        why = "holds no credential: it is longer than 8 KiB"
        raise _UnusableError(why)
    if any(character.isspace() for character in credential):
        why = "holds no credential: it holds white space inside"
        raise _UnusableError(why)
    if any(unicodedata.category(character) == "Cc" for character in credential):
        why = "holds no credential: it holds a control character"
        raise _UnusableError(why)
    return credential


async def _received(reader: asyncio.StreamReader) -> tuple[int, http.client.HTTPMessage, bytes]:
    """Returns a reply's status, headers and body, read whole, as HTTP/1.1 writes them."""
    try:
        first = await reader.readline()
    except ValueError as error:
        raise _UnreadError(None) from error
    if not first:
        why = "the connection closed before a reply"
        raise _NoReplyError(why)
    matched = re.match(rb"HTTP/1\.[0-9] ([0-9]{3})", first)
    if matched is None:
        raise _UnreadError(None)
    status = int(matched[1])
    try:
        lines: list[bytes] = []
        while (line := await reader.readline()).strip():
            lines.append(line)
        if not line:
            why = "the connection closed within the reply's headers"
            raise _NoReplyError(why)
        headers = http.client.parse_headers(io.BytesIO(b"".join(lines)))
        length = headers.get("Content-Length")
        if headers.get("Transfer-Encoding", "").lower() == "chunked":
            content = await _chunks(reader)
        elif length is not None:
            content = await reader.readexactly(int(length))
        else:
            content = await reader.read()
    except (http.client.HTTPException, ValueError) as error:
        raise _UnreadError(status) from error
    return status, headers, content


async def _chunks(reader: asyncio.StreamReader) -> bytes:
    """Returns a body that is sent in chunks, read to its last.

    What follows the last, its trailers, is not read, as the connection closes after it.
    """
    content = b""
    while size := int((await reader.readline()).split(b";", 1)[0], 16):
        content += await reader.readexactly(size)
        await reader.readline()
    return content


def _retry_after(headers: http.client.HTTPMessage) -> int | None:
    """Returns the wait that a `Retry-After` header gives in seconds, where it gives one so."""
    value = (headers.get("Retry-After") or "").strip()
    return int(value) if re.fullmatch(r"[0-9]+", value) else None
