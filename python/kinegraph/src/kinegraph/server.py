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

The body is written whole before the reply is read. So a problem that a server answers before it has
read the body, and then closes on it, may be lost as the body is written, and the call refused as
`server_unreachable`. kinegraph's server reads off the body of a request that it refuses, up to the
most that any of its calls takes; where it refuses the body itself as `too_large`, for being longer
than its call's own bound (API §4), it does not read it. So against it only a body longer than its
call's bound meets this.

Laws:
- the credential is read again for each call, and where what is read would refuse a leaf, the one
  read last is presented, and never none (worker §5);
- an `https://` server is verified against this machine's certificates by the standard library's
  default context, and nothing is asked of one that does not pass: it reads neither
  `SSL_CERT_FILE` nor `SSL_CERT_DIR` from what `Server.told` is given, and takes OpenSSL's
  defaults, which honour the same two names in the process's own environment;
- a reply is waited for 60 seconds beyond the time for which the call asks the server to hold it
  (command line §6).
"""

import asyncio
import contextlib
import http.client
import io
import ipaddress
import json
import re
import ssl
import unicodedata
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import Generic, Literal, TypeVar
from urllib.parse import SplitResult, quote, urlsplit

from pydantic import JsonValue, TypeAdapter, ValidationError

from kinegraph.describe import Context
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

# How a space's name is written, said in each refusal of one.
_SPACE = "a space's name, of text that UTF-8 writes"

Unstarted = Literal["invalid_variable", "invalid_argument", "no_space", "credential_unusable"]
"""Why a worker does not start: the command line's reason for what refuses a leaf."""

ReplyT = TypeVar("ReplyT", bound=Model)


class NotStarted(Exception):  # noqa: N818 -- named as the package names a refusal, `NotAnEffect`
    """A worker is not started, as what it is told would refuse a leaf of the command line.

    `reason` is the command line's reason, and `details` what it states under the keys that the
    reason names (command line §5): `variable` and `expected` for `invalid_variable`, `argument`
    and `expected` for `invalid_argument`, none for `no_space`, and `source` and `why` for
    `credential_unusable`. The message says which variable, or what the code names, is wrong, and
    what to set. None of them holds the credential.
    """

    def __init__(self, why: str, *, reason: Unstarted, details: Mapping[str, str]) -> None:
        """Makes the refusal of a start, with what is wrong and what to set, for its reason."""
        super().__init__(why)
        self.reason: Unstarted = reason
        self.details: Mapping[str, str] = details


@dataclass(frozen=True)
class Answered(Generic[ReplyT]):
    """A call that the server answered with the call's reply."""

    reply: ReplyT


@dataclass(frozen=True)
class Refused:
    """A call that was refused, or may not have been done, as a leaf's refusal says it.

    A problem that comes from the server is carried whole: its `code`, its `reason`, its `title` as
    the message, its `details` and its `fix`. Where no problem came, the reason is the program's
    own: `transient`'s `server_unreachable`, `refused`'s `server_unverified` or `generic`'s
    `reply_unread` (command line §5).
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
        self.space = space  # A text, for the reason that Rust's `Server::space` gives.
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
        variable = environ.get("KINEGRAPH_SERVER")
        if server is None and variable is not None and _address(variable) is None:
            why = f"KINEGRAPH_SERVER holds no server's address: set it to {_ADDRESS}, or unset it"
            details = {"variable": "KINEGRAPH_SERVER", "expected": _ADDRESS}
            raise NotStarted(why, reason="invalid_variable", details=details)
        given = environ.get("KINEGRAPH_CREDENTIAL")
        named = environ.get("KINEGRAPH_CREDENTIAL_FILE")
        if given is not None and named is not None:
            why = (
                "KINEGRAPH_CREDENTIAL and KINEGRAPH_CREDENTIAL_FILE are both set: unset one, and "
                "keep either the credential or the file that holds it"
            )
            expected = "no value where KINEGRAPH_CREDENTIAL is set"
            details = {"variable": "KINEGRAPH_CREDENTIAL_FILE", "expected": expected}
            raise NotStarted(why, reason="invalid_variable", details=details)
        spaced = environ.get("KINEGRAPH_SPACE") if space is None else None
        if spaced is not None and _utf8(spaced) is None:
            why = f"KINEGRAPH_SPACE holds bytes that are not UTF-8: set it to {_SPACE}"
            details = {"variable": "KINEGRAPH_SPACE", "expected": _SPACE}
            raise NotStarted(why, reason="invalid_variable", details=details)
        address = _address(server if server is not None else variable or _DEVELOPMENT)
        if address is None:
            why = f"the server that the code names is no server's address: name {_ADDRESS}"
            details = {"argument": "server", "expected": _ADDRESS}
            raise NotStarted(why, reason="invalid_argument", details=details)
        if space is not None and _utf8(space) is None:
            why = f"the space that the code names holds what UTF-8 does not write: name {_SPACE}"
            details = {"argument": "space", "expected": _SPACE}
            raise NotStarted(why, reason="invalid_argument", details=details)
        space = space if space is not None else spaced
        if not space:
            why = (
                "no space is named: set KINEGRAPH_SPACE to the space whose jobs the worker takes, "
                "or name it where the worker is made"
            )
            raise NotStarted(why, reason="no_space", details={})
        source = given if named is None else Path(named)
        try:
            return cls(address, space, source)
        except _UnusableError as error:
            what, fix, said = "KINEGRAPH_CREDENTIAL", "set it to the credential alone", "variable"
            if isinstance(source, Path):
                what = "the file that KINEGRAPH_CREDENTIAL_FILE names"
                fix = "set KINEGRAPH_CREDENTIAL_FILE to a file that holds the credential alone"
                said = "file"
            why = f"{what} {error}: {fix}"
            details = {"source": said, "why": str(error)}
            raise NotStarted(why, reason="credential_unusable", details=details) from error

    def credential(self) -> str | None:
        """Returns the credential to present: read again, or the one read last where it is none."""
        if self._source is None:
            return None
        with contextlib.suppress(_UnusableError):
            self._last = _credential(self._source)
        return self._last

    async def call(
        self,
        context: Literal[Context.intake, Context.runs, Context.releases, Context.access],
        name: str,
        body: Model | dict[str, JsonValue],
        reply: type[ReplyT] | TypeAdapter[ReplyT],
        *,
        wait_seconds: int = 0,
    ) -> Answered[ReplyT] | Refused:
        """Returns what the server answers to one call: the call's reply, or the refusal.

        `context` is one of the contexts that take a call (API §1). `body` is the call's body: a
        model, written as its schema takes it, or the JSON object of a body of `settle` that an
        attempt gives, written as it is, which may no longer be in its model's form once a secret
        was withheld from it, and which the engine judges. `reply` reads the call's reply: its
        model, or an adapter of the models of which it is one; a member that the model does not
        know is read past, at any depth, whatever the model says of such members (API §9).
        `wait_seconds` is how long the call asks the server to hold it (API §6), beyond which a
        reply is waited for 60 seconds.
        """
        path = f"/v1/spaces/{quote(self.space, safe='')}/{context}/{name}"
        if isinstance(body, Model):
            written = body.written()
        else:
            written = json.dumps(body, ensure_ascii=False, separators=(",", ":"))
        exchanged = await self._exchanged(path, written.encode(), wait_seconds)
        if isinstance(exchanged, Refused):
            return exchanged
        status, headers, given = exchanged
        if status == http.HTTPStatus.OK:
            try:
                if isinstance(reply, TypeAdapter):
                    read = reply.validate_json(given, extra="ignore")
                else:
                    read = reply.model_validate_json(given, extra="ignore")
            except ValidationError:
                return unread(status)
            return Answered(read)
        wait = _retry_after(headers)
        try:
            problem = Problem.model_validate_json(given)
        except ValidationError:
            if status in _IN_FRONT:
                return self._unreachable(f"status {status}, with no problem", wait)
            return unread(status)
        return Refused(
            code=problem.code,
            reason=problem.reason,
            message=problem.title,
            details=problem.details,
            fix=problem.fix,
            retry_after_seconds=wait,
        )

    async def _exchanged(
        self, path: str, content: bytes, wait_seconds: int
    ) -> tuple[int, http.client.HTTPMessage, bytes] | Refused:
        """Returns the reply's status, headers and body, or the refusal where no reply came."""
        patience = wait_seconds + _REPLY_SECONDS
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
            return unread(error.status)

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
            # The connection is never used again, and a close would wait for what is still to be
            # written, which a server that does not read never takes, past the call's bound.
            writer.transport.abort()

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


def unread(status: int | None) -> Refused:
    """Returns the refusal of a reply that is neither the call's nor a problem.

    A worker refuses so too a reply to `take` that hands out a job that is not one as worker §2
    writes it, where a read of a secret names no position of its configuration that holds null.
    """
    return Refused(
        code=Class.generic,
        reason="reply_unread",
        message="The server's reply is neither what the call answers nor a problem.",
        details={} if status is None else {"status": status},
        fix="Ask whoever runs the server, or what stands in front of it, why it answers so.",
    )


def _address(text: str) -> SplitResult | None:
    """Returns a server's address, or None where the text is none (command line §6).

    An address is `http://` or `https://`, a host, and a port from 1 to 65535, and nothing else:
    no user, path but `/`, query or fragment, even empty, IPv6 zone, white space or control.
    """
    try:
        address = urlsplit(text)
        _ = address.port
        host = address.hostname or ""
        bracketed = address.netloc.startswith("[")
        named = bracketed or re.fullmatch(r"[a-z0-9]([a-z0-9.-]*[a-z0-9])?", host) is not None
        # A bracketed host is an IPv6 address alone, where the parse takes other forms too.
        _ = ipaddress.IPv6Address(host) if bracketed else None
    except ValueError:
        return None
    if (
        address.scheme not in {"http", "https"}
        or not named
        or address.port == 0
        or re.search(r"[\s\x00-\x1f\x7f?#%]", text) is not None
        or address.username is not None
        or address.path not in {"", "/"}
        or address.query
        or address.fragment
    ):
        return None
    return address


def _credential(source: str | Path) -> str:
    """Returns the credential that a variable or a file holds, or refuses what is none.

    The white space around it is left out. What is left is no credential where it is empty, not
    UTF-8, longer than 8 KiB, or holds white space inside or a control character (command line §5).
    A file's bytes are read as a variable's are, where those that are not UTF-8 are held as lone
    surrogates, so that each is judged once, and no error that holds what was read is raised.
    """
    if isinstance(source, Path):
        try:
            text = source.read_bytes().decode(errors="surrogateescape")
        except OSError as error:
            why = f"cannot be read: {error.strerror or error}"
            raise _UnusableError(why) from error
    else:
        text = source
    credential = text.strip()
    if not credential:
        why = "holds no credential: it is empty"
        raise _UnusableError(why)
    written = _utf8(credential)
    if written is None:
        why = "holds text that is not UTF-8"
        raise _UnusableError(why)
    if len(written) > _CREDENTIAL_BYTES:
        why = "holds no credential: it is longer than 8 KiB"
        raise _UnusableError(why)
    if any(character.isspace() for character in credential):
        why = "holds no credential: it holds white space inside"
        raise _UnusableError(why)
    if any(unicodedata.category(character) == "Cc" for character in credential):
        why = "holds no credential: it holds a control character"
        raise _UnusableError(why)
    return credential


def _utf8(text: str) -> bytes | None:
    """Returns the text as UTF-8, or None where it holds a lone surrogate, which UTF-8 cannot write.

    Python holds each byte of a variable that is not UTF-8 as one, and the encoding's error would
    hold the text.
    """
    try:
        return text.encode()
    except UnicodeEncodeError:
        return None


async def _received(reader: asyncio.StreamReader) -> tuple[int, http.client.HTTPMessage, bytes]:
    """Returns a reply's status, headers and body, read whole, as HTTP/1.1 writes them.

    The head is bounded, as a line is; the body is read whole, as no page bounds the reply of a
    server that the worker trusts, and the call's bound ends one that never ends.
    """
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
    while line := await reader.readline():
        size = int(line.split(b";", 1)[0], 16)
        if not size:
            return content
        content += await reader.readexactly(size)
        await reader.readline()
    why = "the connection closed within the reply's chunks"
    raise _NoReplyError(why)


def _retry_after(headers: http.client.HTTPMessage) -> int | None:
    """Returns the wait that a `Retry-After` header gives in seconds, where it gives one so."""
    value = (headers.get("Retry-After") or "").strip()
    return int(value) if re.fullmatch(r"[0-9]+", value) and int(value) < 2**64 else None
