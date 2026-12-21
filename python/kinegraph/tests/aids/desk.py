# SPDX-License-Identifier: Apache-2.0
"""What the tests of a worker's server share: the test server on this machine, and more.

The test server, the standard library's, answers each request with the next reply that its test
gives it, and keeps what it was asked. It is written from the worker calls' schemas: it judges
each body that it is asked by the schema of its call, and each reply that it writes whole, with a
JSON body, by the schema of the call's reply or of a problem, and a test that it served fails
with each fault, by the call's name and the pointer of the fault. Each file of the server's tests
serves it. Beside it stand a
beat asked of a server, a server's problem and the header sent beside it, and the variable that
names a credential's file.
"""

import asyncio
import io
import json
import ssl
import threading
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from email.message import Message
from email.parser import BytesHeaderParser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import jsonschema
import pytest
from pydantic import JsonValue
from schemas import definition, schema, validate

from kinegraph.describe import Context
from kinegraph.runs.calls import Beat, BeatReply
from kinegraph.server import Answered, Refused, Server

Reply = Callable[[BaseHTTPRequestHandler], None]

BEAT = Beat(protocol=1, key="k1", attempt=1)

# What every refusal of the test server sends beside its problem.
PROBLEM = ("Content-Type", "application/problem+json")

# The variable of the environment that names the file which holds a worker's credential.
CREDENTIAL_FILE = "KINEGRAPH_CREDENTIAL_FILE"

# The definitions of `worker.v1.json` that each call's body and its reply are judged by.
CALLS = {
    "take": ("Take", "TakeReply"),
    "beat": ("Beat", "BeatReply"),
    "settle": ("Settle", "SettleReply"),
}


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
        self.faults: list[str] = []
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

    # Whether the reply that is written is judged by its schema, as every reply is but one that a
    # test serves out of the schema on purpose, through `unjudged`.
    judged = True

    def do_POST(self) -> None:
        """Keeps the request and judges it, and writes the next reply once it is judged.

        A fault of the judging itself is kept as a fault too, so that none is lost on the server's
        thread, whose errors the standard library does not raise in the test.
        """
        desk = self.server
        assert isinstance(desk, Desk)
        body: JsonValue = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        desk.asked.append(Asked(self.path, self.headers, body))
        name = self.path.rsplit("/", 1)[1]
        asked, answer = CALLS.get(name, (None, None))
        try:
            if asked is None:
                desk.faults.append(f"`{name}` is no call of `worker.v1.json`")
            else:
                desk.faults += judged(
                    f"the body of `{name}`", body, definition("worker.v1.json", asked)
                )
        except Exception as error:  # noqa: BLE001 -- kept as a fault, which fails the test
            desk.faults.append(f"the body of `{name}` could not be judged: {error!r}")
        sent, self.wfile, self.judged = self.wfile, io.BytesIO(), True
        try:
            desk.replies.pop(0)(self)
            written = self.wfile.getvalue()
        finally:
            self.wfile = sent
        try:
            if answer is not None and self.judged:
                desk.faults += reply_faults(name, answer, written)
        except Exception as error:  # noqa: BLE001 -- kept as a fault, which fails the test
            desk.faults.append(f"the reply to `{name}` could not be judged: {error!r}")
        self.wfile.write(written)

    def log_message(self, format: str, *args: object) -> None:  # noqa: A002 -- the library's name
        """Writes no line for a request, so a test says nothing."""


def judged(what: str, value: JsonValue, by: dict[str, JsonValue]) -> list[str]:
    """Returns the fault of a value by a schema, as what is judged and the pointer of the fault."""
    try:
        validate(value, by)
    except jsonschema.ValidationError as fault:
        steps = (str(step).replace("~", "~0").replace("/", "~1") for step in fault.absolute_path)
        pointer = "".join("/" + step for step in steps)
        where = f"`{pointer}`" if pointer else "the root"
        return [f"{what} does not pass at {where}: {fault.message}"]
    return []


def reply_faults(name: str, answer: str, written: bytes) -> list[str]:
    """Returns the faults of a reply to a call, where it is written whole with a JSON body.

    A reply of a problem is judged by `problem.v1.json`, and another of a status of success by
    the definition of the call's reply. A reply that is not one whole message, whose length is its
    body's, with a JSON body, is how a test serves what no server writes, and is not judged.
    """
    head, _, content = written.partition(b"\r\n\r\n")
    status_line, _, fields = head.partition(b"\r\n")
    headers = BytesHeaderParser().parsebytes(fields)
    version, _, rest = status_line.partition(b" ")
    status = rest[:3]
    if not version.startswith(b"HTTP/") or not status.isdigit():
        return []
    if headers["Content-Length"] != str(len(content)):
        return []
    try:
        value: JsonValue = json.loads(content)
    except ValueError:
        return []
    what = f"the reply to `{name}`"
    if headers["Content-Type"] == PROBLEM[1]:
        return judged(what, value, schema("problem.v1.json"))
    if status.startswith(b"2"):
        return judged(what, value, definition("worker.v1.json", answer))
    return []


def needed(reason: str) -> list[str]:
    """Returns the members of the details that `problem.v1.json` requires of a reason, if any."""
    whole = schema("problem.v1.json")
    clauses = whole["allOf"]
    assert isinstance(clauses, list)
    for clause in clauses:
        if member(member(member(clause, "if"), "properties"), "reason") != {"const": reason}:
            continue
        named = member(member(member(clause, "then"), "properties"), "details").get("$ref")
        if not isinstance(named, str):
            return []
        required = member(member(whole, "$defs"), named.rsplit("/", 1)[1]).get("required", [])
        assert isinstance(required, list)
        return [str(name) for name in required]
    return []


def member(value: JsonValue, name: str) -> dict[str, JsonValue]:
    """Returns the member of a JSON object that is named, which is itself an object."""
    assert isinstance(value, dict)
    found = value[name]
    assert isinstance(found, dict)
    return found


def problem(status: int, code: str, reason: str, **details: JsonValue) -> JsonValue:
    """Returns a server's problem of a class and a reason, with the details that the test gives.

    The details are what the test's scenario says, and they hold each member that
    `problem.v1.json` requires of the reason: a problem whose reason needs a member that is not
    given is refused at once, by the reason's name, so that no test serves a problem that no
    server writes. A refusal of `take`, `beat` or `settle` as `forbidden` names `work`, the one
    permission that the schema gives the three calls.
    """
    missing = [member for member in needed(reason) if member not in details]
    if missing:
        refused = f"a problem of `{reason}` needs the details {missing}, which the test gives"
        raise ValueError(refused)
    return {
        "type": f"/v1/reasons/{reason}",
        "status": status,
        "title": f"The {reason} title.",
        "code": code,
        "reason": reason,
        "details": dict(details),
        "fix": f"The {reason} fix.",
    }


def replied(status: int, content: bytes, *headers: tuple[str, str]) -> Reply:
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
    return replied(status, json.dumps(value).encode(), *headers)


def raw(data: bytes) -> Reply:
    """Returns a reply of the bytes given and nothing else, after which the connection closes."""

    def write(clerk: BaseHTTPRequestHandler) -> None:
        clerk.wfile.write(data)

    return write


def unjudged(reply: Reply) -> Reply:
    """Returns a reply that the test server writes without judging it by its schema.

    It is for a reply that a test's scenario says is out of the schema on purpose, to see what
    the worker or its client makes of it. The body that the call was asked is still judged.
    """

    def write(clerk: BaseHTTPRequestHandler) -> None:
        assert isinstance(clerk, Clerk)
        clerk.judged = False
        reply(clerk)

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
    if made.faults:
        pytest.fail(
            "the test server was asked or answered out of its schemas: " + "; ".join(made.faults)
        )


def beat(at: Server, hold_seconds: int = 0) -> Answered[BeatReply] | Refused:
    """Returns what the server answers to one `beat`."""
    return asyncio.run(at.call(Context.runs, "beat", BEAT, BeatReply, hold_seconds=hold_seconds))
