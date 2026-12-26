# SPDX-License-Identifier: Apache-2.0
"""How a reply of HTTP/1.1 is read from a server's connection, whole: its status, headers and body.

What is no reply raises `UnreadError`, with the status where one came first, and a connection that
ends before a whole reply `NoReplyError`.
"""

import asyncio
import http.client
import io
import re


class NoReplyError(Exception):
    """The connection ended before a whole reply came."""


class UnreadError(Exception):
    """What came back is no reply of HTTP, with its status where it gave one."""

    def __init__(self, status: int | None) -> None:
        """Makes the failure, with the reply's status where it gave one."""
        super().__init__(status)
        self.status = status


async def received(reader: asyncio.StreamReader) -> tuple[int, http.client.HTTPMessage, bytes]:
    """Returns a reply's status, headers and body, read whole, as HTTP/1.1 writes them.

    The head is bounded, as a line is; the body is read whole, as no page bounds the reply of a
    server that its caller trusts, and its caller's bound ends one that never ends.
    """
    try:
        first = await reader.readline()
    except ValueError as error:
        raise UnreadError(None) from error
    if not first:
        why = "the connection closed before a reply"
        raise NoReplyError(why)
    matched = re.match(rb"HTTP/1\.[0-9] ([0-9]{3})", first)
    if matched is None:
        raise UnreadError(None)
    status = int(matched[1])
    try:
        lines: list[bytes] = []
        while (line := await reader.readline()).strip():
            lines.append(line)
        if not line:
            why = "the connection closed within the reply's headers"
            raise NoReplyError(why)
        headers = http.client.parse_headers(io.BytesIO(b"".join(lines)))
        length = headers.get("Content-Length")
        if headers.get("Transfer-Encoding", "").lower() == "chunked":
            content = await _chunks(reader)
        elif length is not None:
            content = await reader.readexactly(int(length))
        else:
            content = await reader.read()
    except asyncio.IncompleteReadError as error:
        why = "the connection closed within the reply's body"
        raise NoReplyError(why) from error
    except (http.client.HTTPException, ValueError) as error:
        raise UnreadError(status) from error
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
    raise NoReplyError(why)


def retry_after(headers: http.client.HTTPMessage) -> int | None:
    """Returns the wait that a `Retry-After` header gives in seconds, where it gives one so."""
    value = (headers.get("Retry-After") or "").strip()
    return int(value) if re.fullmatch(r"[0-9]+", value) and int(value) < 2**64 else None
