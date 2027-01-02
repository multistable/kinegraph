# SPDX-License-Identifier: Apache-2.0
"""What the tests of a server's callers share: the test server on this machine, and more.

The test server, the standard library's, answers each request with the next reply that its test
gives it, and keeps what it was asked, and when. It writes each reply when the reply says: at once,
after a wait, once it was asked a call as many times as its test waits for, or at its stop, so that
a test orders a reply after what the worker asks by what happened, not by the clock. A reply held
for a call or for the stop is held for the server's longest hold at most; past it, the server writes
the reply and records a fault, which fails the test. It is written from the schemas of the worker's
calls and of a client's: it judges each body that it is asked by the schema of its call, and each
reply that it writes whole, with a JSON body, as `Server.call` reads it: by the schema of the call's
reply where its status is `200`, and of a problem where it is another, whatever its `Content-Type`.
A test that it served fails with each fault, by the call's name and the pointer of the fault, and
with a call that its test gave no reply for, whose connection it drops, as the Rust test server
does. Each file of the server's tests serves it. Beside it stand a beat asked of a server, a
server's problem and the header sent beside it, the problem `unavailable` that more than one file
sends, the two replies that more than one file gives it, a `beat`'s `go_on` and a `settle`'s
`accepted`, the variable that names a credential's file, and `FIRST_WAIT`, the first wait of the
tests' quick pace.
"""

import asyncio
import io
import json
import ssl
import threading
import time
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from email.message import Message
from email.parser import BytesHeaderParser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import jsonschema
import pytest
from pydantic import JsonValue
from schemas import definition, schema, validate

from kinegraph.formats.describe import Context
from kinegraph.formats.runs.calls import Beat, BeatReply
from kinegraph.server import Answered, Met, Server, written

Reply = Callable[[BaseHTTPRequestHandler], None]

BEAT = Beat(protocol=1, key="k1", attempt=1)

# What every refusal of the test server sends beside its problem.
PROBLEM = ("Content-Type", "application/problem+json")

# The variable of the environment that names the file which holds a worker's or a client's
# credential.
CREDENTIAL_FILE = "KINEGRAPH_CREDENTIAL_FILE"

# The first wait before a refused call is asked again, at the tests' quick pace.
FIRST_WAIT = 0.01

# The longest that the test server holds a reply for what its test waits on, in seconds, unless its
# test gives another through `Desk.holding_at_most`, after which it writes the reply and fails the
# test, so that no test waits for ever on a worker that never asks what it waits on. Less than the
# 4 seconds that a test may last, so that the test fails with the fault and not with its timeout;
# Rust's test server holds ten.
LONGEST_HOLD = 3.0

# The schema of each call, and its definitions that the call's body and its reply are judged by:
# the worker's three, and a client's three of the runs.
CALLS = {
    "take": ("worker.v1.json", "Take", "TakeReply"),
    "beat": ("worker.v1.json", "Beat", "BeatReply"),
    "settle": ("worker.v1.json", "Settle", "SettleReply"),
    "start": ("start.v1.json", "Start", "StartReply"),
    "read": ("read.v1.json", "Read", "ReadReply"),
    "message": ("message.v1.json", "MessageBody", "MessageReply"),
}


def called(path: str) -> str:
    """Returns the name of the call asked at an address: the last step of the address."""
    return path.rsplit("/", 1)[1]


@dataclass(frozen=True)
class Asked:
    """A request that the test server was sent: its address, its headers, its body and when."""

    path: str
    headers: Message
    body: JsonValue
    # The body's bytes, as they were sent.
    content: bytes
    # When the server read it, on the clock of `time.monotonic`.
    at: float

    @property
    def name(self) -> str:
        """Returns the name of the call asked."""
        return called(self.path)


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
        # Rung where the server is asked a call, where it begins to hold a reply, and where it
        # stops; it guards what is asked, the holds and the stop.
        self.changed = threading.Condition()
        self.stopping = False
        # How many replies the server has begun to hold for a call or for its stop, and how many
        # requests it is answering.
        self.holds = 0
        self.answering = 0
        self.longest_hold = LONGEST_HOLD

    @property
    def address(self) -> str:
        """Returns the address at which the test server is asked."""
        return f"{self.scheme}://127.0.0.1:{self.server_port}"

    def handle_error(self, request: object, client_address: object) -> None:
        """Says nothing of a connection that a client gave up, as one that does not verify it."""

    def holding_at_most(self, seconds: float) -> None:
        """Has the server hold a reply for the time given at most, in place of its longest hold.

        It is for a test of a hold that outlasts its longest, which would otherwise wait it out.
        """
        self.longest_hold = seconds

    def awaited(self, calls: int, within: float) -> bool:
        """Waits until the server has been asked as many calls as given, or for the time given.

        Returns whether it was.
        """
        with self.changed:
            return self.changed.wait_for(lambda: len(self.asked) >= calls, within)

    def awaited_holds(self, holds: int, within: float) -> bool:
        """Waits until the server has begun to hold as many replies as given, or for the time given.

        Returns whether it has: a reply held for a call waits from then on for the call, or for
        the stop.
        """
        with self.changed:
            return self.changed.wait_for(lambda: self.holds >= holds, within)

    def asked_of(self, call: str) -> int:
        """Returns how many times the server was asked the call of the name given."""
        return sum(asked.name == call for asked in self.asked)

    def ring(self) -> None:
        """Stops holding replies, and waits until each request is answered and judged.

        Each held reply is written at once, with no fault, so that a fault of its judging is found
        before the server's faults are read. The wait lasts the longest hold at most; where a
        request is still being answered then, the server records a fault that says so, which fails
        the test. Rust's test server waits on each of its connections with no such limit.
        """
        with self.changed:
            self.stopping = True
            self.changed.notify_all()
            if not self.changed.wait_for(lambda: not self.answering, self.longest_hold):
                self.faults.append("a request was still being answered as the server stopped")


class Clerk(BaseHTTPRequestHandler):
    """The test server's clerk: takes a `POST`, keeps it, and answers with the next reply."""

    protocol_version = "HTTP/1.1"

    # Whether the reply that is written is judged by its schema, as every reply is but one that a
    # test serves out of the schema on purpose, through `unjudged`.
    judged = True

    def do_POST(self) -> None:
        """Keeps the request, when it was read, and answers it, counting it until it is answered.

        A fault of the judging itself is kept as a fault too, so that none is lost on the server's
        thread, whose errors the standard library does not raise in the test.
        """
        desk = self.server
        assert isinstance(desk, Desk)
        content = self.rfile.read(int(self.headers["Content-Length"]))
        body: JsonValue = json.loads(content)
        asked = Asked(self.path, self.headers, body, content, time.monotonic())
        with desk.changed:
            desk.asked.append(asked)
            desk.answering += 1
            desk.changed.notify_all()
        try:
            self.answer(desk, asked)
        finally:
            with desk.changed:
                desk.answering -= 1
                desk.changed.notify_all()

    def answer(self, desk: Desk, asked: Asked) -> None:
        """Judges the request, and writes the next reply once it is judged, judging it too."""
        name = asked.name
        stated, defined, answer = CALLS.get(name, (None, None, None))
        try:
            if stated is None or defined is None:
                desk.faults.append(f"`{name}` is no call of the worker's or of a client's")
            else:
                desk.faults += judged(
                    f"the body of `{name}`", asked.body, definition(stated, defined)
                )
        except Exception as error:  # noqa: BLE001 -- kept as a fault, which fails the test
            desk.faults.append(f"the body of `{name}` could not be judged: {error!r}")
        # The reply is taken in one step, since each request is answered on a thread of its own:
        # two that asked whether one was left could both find the last.
        try:
            reply = desk.replies.pop(0)
        except IndexError:
            reply = unanswered
        sent, self.wfile, self.judged = self.wfile, io.BytesIO(), True
        try:
            reply(self)
            written = self.wfile.getvalue()
        finally:
            self.wfile = sent
        try:
            if stated is not None and answer is not None and self.judged:
                desk.faults += reply_faults(name, (stated, answer), written)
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


def reply_faults(name: str, answer: tuple[str, str], written: bytes) -> list[str]:
    """Returns the faults of a reply to a call, where it is written whole with a JSON body.

    It is judged as `Server.call` reads it: a reply of `200` by the definition of the call's
    reply, and one of any other status by `problem.v1.json`, whatever its `Content-Type`. A reply
    that is not one whole message, whose length is its body's, with a JSON body, is how a test
    serves what no server writes, and is not judged.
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
    if status == b"200":
        return judged(what, value, definition(*answer))
    return judged(what, value, schema("problem.v1.json"))


def problem(status: int, code: str, reason: str, **details: JsonValue) -> JsonValue:
    """Returns a server's problem of a class and a reason, with the details that the test gives.

    The details are what the test's scenario says. The problem is judged by `problem.v1.json` as
    it is built, and one that does not pass is refused at once with its faults, so that no test
    serves a problem that no server writes. A refusal of `take`, `beat` or `settle` as `forbidden`
    names `work`, the permission that each of the three asks in the table of the runs' calls, in
    §7.1 of `docs/spec/api.md`.
    """
    built: JsonValue = {
        "type": f"/v1/reasons/{reason}",
        "status": status,
        "title": f"The {reason} title.",
        "code": code,
        "reason": reason,
        "details": dict(details),
        "fix": f"The {reason} fix.",
    }
    faults = judged(f"a problem of `{reason}`", built, schema("problem.v1.json"))
    if faults:
        refused = "; ".join(faults)
        raise ValueError(refused)
    return built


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


# A server's refusal of a call as `unavailable`: the body of its 503.
UNAVAILABLE = problem(503, "transient", "unavailable")

# The reply to a `beat` that says `go_on`: the worker goes on with the attempt.
GO_ON = answered(200, {"verdict": "go_on"})

# The reply to a `settle` that says `accepted`: the attempt is settled as the worker said.
ACCEPTED = answered(200, {"verdict": "accepted"})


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


def unanswered(clerk: BaseHTTPRequestHandler) -> None:
    """Writes nothing to a call that its test gave no reply for, and records the fault that says so.

    The connection is then dropped, so that the worker reads no reply, and the fault fails the test.
    """
    desk = clerk.server
    assert isinstance(desk, Desk)
    desk.faults.append(f"`{called(clerk.path)}` was asked, and no reply was given")
    clerk.close_connection = True


def late(seconds: float, reply: Reply) -> Reply:
    """Returns a reply that is written after a wait."""

    def write(clerk: BaseHTTPRequestHandler) -> None:
        threading.Event().wait(seconds)
        reply(clerk)

    return write


def after(call: str, times: int, reply: Reply) -> Reply:
    """Returns a reply written once the server was asked a call as many times as given.

    The calls asked before count. The reply is written where the server stops first too, and past
    its longest hold, with a fault that fails the test: a reply that its test orders after what the
    worker asks, whatever the scheduler does.
    """

    def write(clerk: BaseHTTPRequestHandler) -> None:
        desk = clerk.server
        assert isinstance(desk, Desk)
        with desk.changed:
            desk.holds += 1
            desk.changed.notify_all()
            came = desk.changed.wait_for(
                lambda: desk.stopping or desk.asked_of(call) >= times, desk.longest_hold
            )
            if not came:
                name, seen = called(clerk.path), desk.asked_of(call)
                desk.faults.append(
                    f"the reply to `{name}` was held for `{call}` asked {times} times, "
                    f"and it was asked {seen}"
                )
        reply(clerk)

    return write


def held(reply: Reply) -> Reply:
    """Returns a reply written only where the server stops, or past its longest hold, with a fault.

    It is a call that the worker asks and that is answered only after its test is done; the fault
    fails the test.
    """

    def write(clerk: BaseHTTPRequestHandler) -> None:
        desk = clerk.server
        assert isinstance(desk, Desk)
        with desk.changed:
            desk.holds += 1
            desk.changed.notify_all()
            if not desk.changed.wait_for(lambda: desk.stopping, desk.longest_hold):
                name = called(clerk.path)
                desk.faults.append(
                    f"the reply to `{name}` was held for the server's stop, which did not come"
                )
        reply(clerk)

    return write


def serving(tls: ssl.SSLContext | None) -> Iterator[Desk]:
    """Serves a test server for as long as the test runs, and then stops it.

    Its stop writes each reply that it holds, waits until each request is answered and judged, for
    its longest hold at most, and then fails the test with each fault found, and with one that
    says that a request was still being answered where the wait gave up.
    """
    made = Desk(tls)
    # The server looks for its stop each hundredth of a second, so that a test ends at once.
    threading.Thread(target=made.serve_forever, args=(0.01,), daemon=True).start()
    yield made
    made.ring()
    made.shutdown()
    made.server_close()
    if made.faults:
        pytest.fail(
            "the test server was asked or answered out of its schemas: " + "; ".join(made.faults)
        )


def beat(at: Server, wait_seconds: int = 0) -> Answered[BeatReply] | Met:
    """Returns what the server answers to one `beat`."""
    return asyncio.run(
        at.call(Context.runs, "beat", written(BEAT), BeatReply, wait_seconds=wait_seconds)
    )
