# SPDX-License-Identifier: Apache-2.0
"""How a call reaches its server, and what comes back.

The calls are made to a test server on this machine, the standard library's, which answers each
request with the next reply that its test gives it. What a worker is told is in
`test_server_told.py`.
"""

import asyncio
import dataclasses
import json
import shutil
import socket
import ssl
import subprocess
import threading
from collections.abc import Callable, Iterator
from dataclasses import dataclass
from email.message import Message
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest
from pydantic import JsonValue

from kinegraph import server
from kinegraph.problem import Class
from kinegraph.runs.calls import Beat, BeatReply, BeatVerdict
from kinegraph.server import Answered, Refused, Server

Reply = Callable[[BaseHTTPRequestHandler], None]

BEAT = Beat(protocol=1, key="k1", attempt=1)

CREDENTIAL_FILE = "KINEGRAPH_CREDENTIAL_FILE"

# A wait written as the instant at which to ask again, which the library does not read.
DATE = "Mon, 21 Dec 2026 07:28:00 GMT"

UNAVAILABLE: JsonValue = {
    "type": "/v1/reasons/unavailable",
    "status": 503,
    "title": "The server could not finish what was asked.",
    "code": "transient",
    "reason": "unavailable",
    "details": {},
    "fix": "Make the same request again.",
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
        super().__init__(("127.0.0.1", 0), Handler)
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


class Handler(BaseHTTPRequestHandler):
    """Takes a `POST`, keeps it, and answers with the test server's next reply."""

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


def written(status: int, content: bytes, *headers: tuple[str, str]) -> Reply:
    """Returns a reply of a status and a body, with its length and the headers given."""

    def write(handler: BaseHTTPRequestHandler) -> None:
        handler.send_response(status)
        for name, value in headers:
            handler.send_header(name, value)
        handler.send_header("Content-Length", str(len(content)))
        handler.end_headers()
        handler.wfile.write(content)

    return write


def answered(status: int, value: JsonValue, *headers: tuple[str, str]) -> Reply:
    """Returns a reply of a status and a JSON body."""
    return written(status, json.dumps(value).encode(), *headers)


def raw(data: bytes) -> Reply:
    """Returns a reply of the bytes given and nothing else, after which the connection closes."""

    def write(handler: BaseHTTPRequestHandler) -> None:
        handler.wfile.write(data)

    return write


def late(seconds: float, reply: Reply) -> Reply:
    """Returns a reply that is written after a wait."""

    def write(handler: BaseHTTPRequestHandler) -> None:
        threading.Event().wait(seconds)
        reply(handler)

    return write


@pytest.fixture
def desk() -> Iterator[Desk]:
    """A test server over plain HTTP, served on a thread of its own for the test's length."""
    yield from serving(None)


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
    return asyncio.run(at.call("runs", "beat", BEAT, BeatReply, hold_seconds=hold_seconds))


def test_a_call_is_a_post_of_its_body_at_its_address_with_the_credential(
    desk: Desk, tmp_path: Path
) -> None:
    """A call posts its body at its context's and its name's address, with no `Origin` header.

    Scenario: a worker in the space `a/b` beats twice, with the credential's file changed between
    the two, and is answered `go_on` each time.

    Expected behavior:
    - each is answered with the call's reply;
    - each is asked at the call's address, with the space's name as one segment;
    - each body is the beat, as JSON;
    - each presents the credential as its file then held it, and no `Origin` header.
    """
    held = tmp_path / "credential"
    held.write_text("one")
    told = Server.told(desk.address, "a/b", {CREDENTIAL_FILE: str(held)})
    desk.replies += [answered(200, {"verdict": "go_on"})] * 2

    first = beat(told)
    held.write_text("two")
    second = beat(told)

    assert first == second == Answered(BeatReply(verdict=BeatVerdict.go_on))
    assert [asked.path for asked in desk.asked] == ["/v1/spaces/a%2Fb/runs/beat"] * 2
    assert [asked.body for asked in desk.asked] == [{"protocol": 1, "key": "k1", "attempt": 1}] * 2
    assert [asked.headers["Authorization"] for asked in desk.asked] == ["Bearer one", "Bearer two"]
    assert [asked.headers["Content-Type"] for asked in desk.asked] == ["application/json"] * 2
    assert [asked.headers["Origin"] for asked in desk.asked] == [None, None]


def test_with_no_credential_none_is_presented(desk: Desk) -> None:
    """A worker that has no credential sends no `Authorization` header.

    Scenario: a worker told no credential beats.

    Expected behavior:
    - the request has no `Authorization` header.
    """
    desk.replies.append(answered(200, {"verdict": "stop"}))

    beat(Server.told(desk.address, "shop", {}))

    assert desk.asked[0].headers["Authorization"] is None


def test_a_problem_is_carried_whole(desk: Desk) -> None:
    """A server's problem is the call's refusal, member for member, with the wait that it gives.

    Scenario: a beat is answered `unavailable` with `Retry-After: 15`, and then with the same
    problem with the header as a date, and with no such header.

    Expected behavior:
    - the refusal holds the problem's class, reason, title, details and fix;
    - its wait is 15 seconds where the header gives seconds, and none where it gives a date or is
      not there.
    """
    problem = ("Content-Type", "application/problem+json")
    desk.replies += [answered(503, UNAVAILABLE, problem, ("Retry-After", "15"))]
    desk.replies += [answered(503, UNAVAILABLE, problem, ("Retry-After", DATE))]
    desk.replies += [answered(503, UNAVAILABLE, problem)]
    told = Server.told(desk.address, "shop", {})

    refused = [beat(told), beat(told), beat(told)]

    said = Refused(
        code=Class.transient,
        reason="unavailable",
        message="The server could not finish what was asked.",
        details={},
        fix="Make the same request again.",
        retry_after_seconds=15,
    )
    assert refused == [said, *[dataclasses.replace(said, retry_after_seconds=None)] * 2]


@pytest.mark.parametrize(
    ("reply", "details"),
    [
        pytest.param(answered(200, {"verdict": "maybe"}), {"status": 200}, id="not-the-reply"),
        pytest.param(written(400, b"<html></html>"), {"status": 400}, id="not-a-problem"),
        pytest.param(raw(b"HELLO\r\n\r\n"), {}, id="not-http"),
        pytest.param(
            raw(b"HTTP/1.1 200 OK\r\nContent-Length: x\r\n\r\n"), {"status": 200}, id="no-length"
        ),
    ],
)
def test_a_reply_that_is_neither_the_calls_nor_a_problem_is_unread(
    desk: Desk, reply: Reply, details: dict[str, JsonValue]
) -> None:
    """What is neither the call's reply nor a problem is refused as `reply_unread`.

    Scenario: a beat is answered with a verdict that is none, a page with a status that refuses,
    a line that is no reply of HTTP, and a length that is no number.

    Expected behavior:
    - the call is refused as `generic`'s `reply_unread`, with the status where one came.
    """
    desk.replies.append(reply)

    refused = beat(Server.told(desk.address, "shop", {}))

    assert isinstance(refused, Refused)
    assert (refused.code, refused.reason, refused.details) == (
        Class.generic,
        "reply_unread",
        details,
    )


@pytest.mark.parametrize(
    ("reply", "why", "wait"),
    [
        pytest.param(
            written(502, b"<html></html>", ("Retry-After", "3")),
            "status 502, with no problem",
            3,
            id="in-front",
        ),
        pytest.param(
            raw(b""), "the connection failed: the connection closed before", None, id="closed"
        ),
        pytest.param(
            raw(b"HTTP/1.1 200 OK\r\n"),
            "the connection failed: the connection closed within the reply's headers",
            None,
            id="cut",
        ),
        pytest.param(
            raw(b"HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\n{}"),
            "the connection failed: ",
            None,
            id="short",
        ),
    ],
)
def test_a_reply_that_does_not_come_from_the_server_is_no_reply(
    desk: Desk, reply: Reply, why: str, wait: int | None
) -> None:
    """Where the server's reply does not come, the call is refused as `server_unreachable`.

    Scenario: a beat is answered by something in front of the server with a page and a wait, and
    then by a connection that closes before a reply, within its headers and within its body.

    Expected behavior:
    - the call is refused as `transient`'s `server_unreachable`, naming the server and why;
    - the wait is the one that the header gives, where one does.
    """
    desk.replies.append(reply)

    refused = beat(Server.told(desk.address, "shop", {}))

    assert isinstance(refused, Refused)
    assert (refused.code, refused.reason) == (Class.transient, "server_unreachable")
    assert refused.details["server"] == desk.address
    assert str(refused.details["why"]).startswith(why)
    assert refused.retry_after_seconds == wait


def test_a_server_that_no_one_listens_for_is_no_reply() -> None:
    """A connection that is refused is no reply.

    Scenario: a beat is asked of a port on which nothing listens.

    Expected behavior:
    - the call is refused as `server_unreachable`, saying that the connection failed.
    """
    with socket.socket() as taken:
        taken.bind(("127.0.0.1", 0))
        port = taken.getsockname()[1]

    refused = beat(Server.told(f"http://127.0.0.1:{port}", "shop", {}))

    assert isinstance(refused, Refused)
    assert refused.reason == "server_unreachable"
    assert str(refused.details["why"]).startswith("the connection failed: ")


def test_a_reply_is_waited_for_beyond_the_hold_and_no_longer(
    desk: Desk, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A reply is waited for the time that the call asks the server to hold it, and a bound more.

    Scenario: with the bound made a fifth of a second, a beat that asks a hold of one second is
    answered after half a second, and a beat that asks none is answered after the same wait.

    Expected behavior:
    - the first is answered;
    - the second is refused as `server_unreachable`, saying how long it waited.
    """
    monkeypatch.setattr(server, "_REPLY_SECONDS", 0.2)
    desk.replies += [late(0.5, answered(200, {"verdict": "go_on"}))] * 2
    told = Server.told(desk.address, "shop", {})

    held = beat(told, hold_seconds=1)
    unheld = beat(told)

    assert held == Answered(BeatReply(verdict=BeatVerdict.go_on))
    assert isinstance(unheld, Refused)
    assert unheld.details["why"] == "no reply came within 0.2 seconds"


@pytest.mark.parametrize(
    "reply",
    [
        pytest.param(
            raw(
                b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n"
                b'9;x=y\r\n{"verdict\r\n9\r\n": "stop"\r\n1\r\n}\r\n0\r\nA: b\r\n\r\n'
            ),
            id="chunks",
        ),
        pytest.param(raw(b'HTTP/1.0 200 OK\r\n\r\n{"verdict": "stop"}'), id="to-the-end"),
    ],
)
def test_a_body_is_read_whole_however_it_is_sent(desk: Desk, reply: Reply) -> None:
    """A body sent in chunks, or until the connection closes, is read whole.

    Scenario: a beat is answered with a body in three chunks with an extension and a trailer, and
    then with one that has no length and ends where the connection does.

    Expected behavior:
    - each is answered with the call's reply.
    """
    desk.replies.append(reply)

    answer = beat(Server.told(desk.address, "shop", {}))

    assert answer == Answered(BeatReply(verdict=BeatVerdict.stop))


@pytest.fixture
def certified(tmp_path: Path) -> Iterator[tuple[Desk, Path]]:
    """A test server over TLS, whose certificate, made for the test, no system holds."""
    openssl = shutil.which("openssl")
    assert openssl is not None
    key, certificate = tmp_path / "key.pem", tmp_path / "certificate.pem"
    subprocess.run(
        [
            *(openssl, "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1"),
            *("-nodes", "-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1"),
            *("-days", "1", "-keyout", str(key), "-out", str(certificate)),
        ],
        check=True,
        capture_output=True,
    )
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(certificate, key)
    for made in serving(tls):
        yield made, certificate


def test_an_https_server_is_verified_against_this_machines_certificates(
    certified: tuple[Desk, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """An `https://` server is asked only where its certificate is verified, by the machine's own.

    Scenario: a server over TLS is beaten for with the machine's certificates, and then with
    `SSL_CERT_FILE` naming its certificate.

    Expected behavior:
    - the first is refused as `refused`'s `server_unverified`, whose fix names `SSL_CERT_FILE`;
    - the server is asked nothing for it;
    - the second is answered.
    """
    desk, certificate = certified
    desk.replies.append(answered(200, {"verdict": "go_on"}))
    monkeypatch.delenv("SSL_CERT_FILE", raising=False)

    refused = beat(Server.told(desk.address, "shop", {}))
    asked = len(desk.asked)
    monkeypatch.setenv("SSL_CERT_FILE", str(certificate))
    answer = beat(Server.told(desk.address, "shop", {}))

    assert isinstance(refused, Refused)
    assert (refused.code, refused.reason) == (Class.refused, "server_unverified")
    assert "SSL_CERT_FILE" in refused.fix
    assert asked == 0
    assert answer == Answered(BeatReply(verdict=BeatVerdict.go_on))
