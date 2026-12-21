# SPDX-License-Identifier: Apache-2.0
"""What the tests of a worker's server share: the test server on this machine, and more.

The test server, the standard library's, answers each request with the next reply that its test
gives it, and keeps what it was asked. Each file of the server's tests serves it. Beside it stand a
beat asked of a server, a server's problem and the header sent beside it, and the variable that
names a credential's file.
"""

import asyncio
import json
import ssl
import threading
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from email.message import Message
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

from pydantic import JsonValue

from kinegraph.describe import Context
from kinegraph.runs.calls import Beat, BeatReply
from kinegraph.server import Answered, Refused, Server

Reply = Callable[[BaseHTTPRequestHandler], None]

BEAT = Beat(protocol=1, key="k1", attempt=1)

# What every refusal of the test server sends beside its problem.
PROBLEM = ("Content-Type", "application/problem+json")

# The variable of the environment that names the file which holds a worker's credential.
CREDENTIAL_FILE = "KINEGRAPH_CREDENTIAL_FILE"


@dataclass(frozen=True)
class Asked:
    """A request that the test server was sent: its address, its headers and its body."""

    path: str
    headers: Message
    body: JsonValue


class Desk(ThreadingHTTPServer):
    """A test server on this machine, which answers each request with the next of its replies."""

    def __init__(self, tls: ssl.SSLContext | None) -> None:
        """Listens on a port that the system picks, over TLS where a context is given."""
        super().__init__(("127.0.0.1", 0), Clerk)
        if tls is not None:
            self.socket = tls.wrap_socket(self.socket, server_side=True)
        self.replies: list[Reply] = []
        self.asked: list[Asked] = []
        self.scheme = "http" if tls is None else "https"

    @property
    def address(self) -> str:
        """Returns the address at which the test server is asked."""
        return f"{self.scheme}://127.0.0.1:{self.server_port}"

    def handle_error(self, request: object, client_address: object) -> None:
        """Says nothing of a connection that a client gave up, as one that does not verify it."""


class Clerk(BaseHTTPRequestHandler):
    """The test server's clerk: takes a `POST`, keeps it, and answers with the next reply."""

    protocol_version = "HTTP/1.1"

    def do_POST(self) -> None:
        """Keeps the request, and writes the next reply."""
        desk = self.server
        assert isinstance(desk, Desk)
        body: JsonValue = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        desk.asked.append(Asked(self.path, self.headers, body))
        desk.replies.pop(0)(self)

    def log_message(self, format: str, *args: object) -> None:  # noqa: A002 -- the library's name
        """Writes no line for a request, so a test says nothing."""


def problem(status: int, code: str, reason: str) -> JsonValue:
    """Returns a server's problem of a class and a reason."""
    return {
        "type": f"/v1/reasons/{reason}",
        "status": status,
        "title": f"The {reason} title.",
        "code": code,
        "reason": reason,
        "details": {},
        "fix": f"The {reason} fix.",
    }


def written(status: int, content: bytes, *headers: tuple[str, str]) -> Reply:
    """Returns a reply of a status and a body, with its length and the headers given."""

    def write(clerk: BaseHTTPRequestHandler) -> None:
        clerk.send_response(status)
        for name, value in headers:
            clerk.send_header(name, value)
        clerk.send_header("Content-Length", str(len(content)))
        clerk.end_headers()
        clerk.wfile.write(content)

    return write


def answered(status: int, value: JsonValue, *headers: tuple[str, str]) -> Reply:
    """Returns a reply of a status and a JSON body."""
    return written(status, json.dumps(value).encode(), *headers)


def raw(data: bytes) -> Reply:
    """Returns a reply of the bytes given and nothing else, after which the connection closes."""

    def write(clerk: BaseHTTPRequestHandler) -> None:
        clerk.wfile.write(data)

    return write


def late(seconds: float, reply: Reply) -> Reply:
    """Returns a reply that is written after a wait."""

    def write(clerk: BaseHTTPRequestHandler) -> None:
        threading.Event().wait(seconds)
        reply(clerk)

    return write


def serving(tls: ssl.SSLContext | None) -> Iterator[Desk]:
    """Serves a test server for as long as the test runs, and then stops it."""
    made = Desk(tls)
    # The server looks for its stop each hundredth of a second, so that a test ends at once.
    threading.Thread(target=made.serve_forever, args=(0.01,), daemon=True).start()
    yield made
    made.shutdown()
    made.server_close()


def beat(at: Server, hold_seconds: int = 0) -> Answered[BeatReply] | Refused:
    """Returns what the server answers to one `beat`."""
    return asyncio.run(
        at.call(Context.runs, "beat", BEAT.written(), BeatReply, hold_seconds=hold_seconds)
    )
