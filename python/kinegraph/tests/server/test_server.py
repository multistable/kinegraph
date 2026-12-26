# SPDX-License-Identifier: Apache-2.0
"""How a call reaches its server, and what comes back.

The calls are made to the test server of `desk.py`. How a server is reached, its port, the
certificate and the name that verify it, and its reading, is in `test_server_reached.py`, what
a worker or a client is told in `test_server_told.py`, how a reply is read past what it does not
know in `test_server_read.py`, and how the test server judges what it is asked and what it answers
in `test_server_desk.py`.
"""

import dataclasses
import socket
from pathlib import Path

import pytest
from desk import (
    CREDENTIAL_FILE,
    GO_ON,
    PROBLEM,
    UNAVAILABLE,
    Desk,
    Reply,
    answered,
    beat,
    late,
    raw,
    replied,
    unjudged,
)
from pydantic import JsonValue

from kinegraph import server
from kinegraph.formats.problem import Class
from kinegraph.formats.runs.calls import BeatReply, BeatVerdict
from kinegraph.server import Answered, Met, Server

# A wait written as the instant at which to ask again, which the library does not read.
DATE = "Mon, 21 Dec 2026 07:28:00 GMT"

# A wait in seconds one past the most that 64 bits hold, which the library reads as none.
PAST_64_BITS = str(2**64)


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
    - each presents the credential as its file then held it, and no `Origin` header;
    - each names the test server's host and port as its `Host`, and takes JSON or a problem back;
    - each asks that its connection close after the reply.
    """
    held = tmp_path / "credential"
    held.write_text("one")
    told = Server.told(desk.address, "a/b", {CREDENTIAL_FILE: str(held)})
    desk.replies += [GO_ON] * 2

    first = beat(told)
    held.write_text("two")
    second = beat(told)

    assert first == second == Answered(BeatReply(verdict=BeatVerdict.go_on))
    assert [asked.path for asked in desk.asked] == ["/v1/spaces/a%2Fb/runs/beat"] * 2
    assert [asked.body for asked in desk.asked] == [{"protocol": 1, "key": "k1", "attempt": 1}] * 2
    assert [asked.headers["Authorization"] for asked in desk.asked] == ["Bearer one", "Bearer two"]
    assert [asked.headers["Content-Type"] for asked in desk.asked] == ["application/json"] * 2
    assert [asked.headers["Origin"] for asked in desk.asked] == [None, None]
    authority = desk.address.removeprefix("http://")
    assert [asked.headers["Host"] for asked in desk.asked] == [authority] * 2
    accepted = "application/json, application/problem+json"
    assert [asked.headers["Accept"] for asked in desk.asked] == [accepted] * 2
    assert [asked.headers["Connection"] for asked in desk.asked] == ["close"] * 2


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
    problem with the header as a date, as a number that 64 bits do not hold, and with no such
    header.

    Expected behavior:
    - the refusal holds the problem's class, reason, title, details and fix;
    - its wait is 15 seconds where the header gives seconds, and none where it gives a date, a
      number past what 64 bits hold, or is not there.
    """
    desk.replies += [answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", "15"))]
    desk.replies += [answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", DATE))]
    desk.replies += [answered(503, UNAVAILABLE, PROBLEM, ("Retry-After", PAST_64_BITS))]
    desk.replies += [answered(503, UNAVAILABLE, PROBLEM)]
    told = Server.told(desk.address, "shop", {})

    refused = [beat(told), beat(told), beat(told), beat(told)]

    said = Met(
        code=Class.transient,
        reason="unavailable",
        message="The unavailable title.",
        details={},
        fix="The unavailable fix.",
        retry_after_seconds=15,
    )
    assert refused == [said, *[dataclasses.replace(said, retry_after_seconds=None)] * 3]


@pytest.mark.parametrize(
    ("reply", "details"),
    [
        pytest.param(unjudged(answered(200, {"verdict": 1})), {"status": 200}, id="not-the-reply"),
        pytest.param(replied(400, b"<html></html>"), {"status": 400}, id="not-a-problem"),
        pytest.param(raw(b"HELLO\r\n\r\n"), {}, id="not-http"),
        pytest.param(
            raw(b"HTTP/1.1 200 OK\r\nContent-Length: x\r\n\r\n"), {"status": 200}, id="no-length"
        ),
        pytest.param(raw(b"HTTP/1.1 200 " + b"x" * 70_000 + b"\r\n\r\n"), {}, id="long-status"),
        pytest.param(
            raw(b"HTTP/1.1 200 OK\r\n" + b"A: b\r\n" * 101 + b"\r\n"),
            {"status": 200},
            id="many-headers",
        ),
    ],
)
def test_a_reply_that_is_neither_the_calls_nor_a_problem_is_unread(
    desk: Desk, reply: Reply, details: dict[str, JsonValue]
) -> None:
    """What is neither the call's reply nor a problem is refused as `reply_unread`.

    Scenario: a beat is answered with a reply whose `verdict` is no text, which the schema of the
    beat's reply refuses, so the test server serves it unjudged; a page with a status that refuses,
    a line that is no reply of HTTP, a length that is no number, a status line longer than the
    reader takes, and more headers than the standard library reads.

    Expected behavior:
    - the call is refused as `generic`'s `reply_unread`, with the status where one came.
    """
    desk.replies.append(reply)

    refused = beat(Server.told(desk.address, "shop", {}))

    assert isinstance(refused, Met)
    assert (refused.code, refused.reason, refused.details) == (
        Class.generic,
        "reply_unread",
        details,
    )


@pytest.mark.parametrize(
    ("reply", "why", "wait"),
    [
        *[
            pytest.param(
                replied(status, b"<html></html>", ("Retry-After", "3")),
                f"status {status}, with no problem",
                3,
                id=f"in-front-{status}",
            )
            for status in (429, 502, 503, 504)
        ],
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
            "the connection failed: the connection closed within the reply's body",
            None,
            id="short",
        ),
        pytest.param(
            raw(b'HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\n{"verdict\r\n'),
            "the connection failed: the connection closed within the reply's chunks",
            None,
            id="chunks-cut",
        ),
        pytest.param(
            raw(b'HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n9\r\n{"ve'),
            "the connection failed: the connection closed within the reply's body",
            None,
            id="chunk-short",
        ),
    ],
)
def test_a_reply_that_does_not_come_from_the_server_is_no_reply(
    desk: Desk, reply: Reply, why: str, wait: int | None
) -> None:
    """Where the server's reply does not come, the call is refused as `server_unreachable`.

    Scenario: a beat is answered by something in front of the server with a page and a wait, with
    each status that one answers so, and then by a connection that closes before a reply, within
    its headers, within its body, which its `Content-Length` counts longer than what came before
    the close, between its chunks, and within a chunk.

    Expected behavior:
    - the call is refused as `transient`'s `server_unreachable`, naming the server and why;
    - the wait is the one that the header gives, where one does.
    """
    desk.replies.append(reply)

    refused = beat(Server.told(desk.address, "shop", {}))

    assert isinstance(refused, Met)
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

    assert isinstance(refused, Met)
    assert refused.reason == "server_unreachable"
    assert str(refused.details["why"]).startswith("the connection failed: ")


@pytest.mark.parametrize(
    "host", [pytest.param("a..b", id="empty-label"), pytest.param("a" * 64 + ".b", id="long-label")]
)
def test_a_host_that_its_codec_cannot_write_is_no_reply(host: str) -> None:
    """A host's name that the IDNA codec cannot write is no reply, and asks no network.

    Scenario: a beat is asked of a host whose name holds an empty label, and of one whose label is
    64 characters long, one past the most that a label of the system's names holds.

    Expected behavior:
    - the call is refused as `server_unreachable`, saying that the connection failed, as the
      codec refused the name before any lookup.
    """
    refused = beat(Server.told(f"http://{host}:5463", "shop", {}))

    assert isinstance(refused, Met)
    assert (refused.code, refused.reason) == (Class.transient, "server_unreachable")
    assert str(refused.details["why"]).startswith("the connection failed: encoding with 'idna'")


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
    desk.replies += [late(0.5, GO_ON)] * 2
    told = Server.told(desk.address, "shop", {})

    held = beat(told, wait_seconds=1)
    unheld = beat(told)

    assert held == Answered(BeatReply(verdict=BeatVerdict.go_on))
    assert isinstance(unheld, Met)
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


def test_a_refused_call_waits_its_retry_after_or_from_a_second_doubling_to_thirty() -> None:
    """A refused call waits as its `Retry-After` says, or from 1 second, doubling to 30.

    Scenario: the wait is read for a refusal that says `Retry-After: 7`, after three refusals, and
    for one that says no wait, after each count of refusals from none to six; and the asking
    seconds are read as the module states them. The other tests make each of them short. The
    waits and the asking seconds are the module's own, which no page states.

    Expected behavior:
    - the wait that the header gives wins over the count;
    - with none, the waits are 1, 2, 4, 8, 16, 30 and 30 seconds;
    - a client asks a refused call again for 60 seconds.
    """
    said = Met(
        code=Class.transient,
        reason="unavailable",
        message="The unavailable title.",
        details={},
        fix="The unavailable fix.",
        retry_after_seconds=7,
    )
    unsaid = dataclasses.replace(said, retry_after_seconds=None)

    assert server.waited(said, 3) == said.retry_after_seconds
    assert [server.waited(unsaid, refusals) for refusals in range(7)] == [1, 2, 4, 8, 16, 30, 30]
    assert [server.ASKING_SECONDS] == [60]
