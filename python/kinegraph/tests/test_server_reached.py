# SPDX-License-Identifier: Apache-2.0
"""How a server is reached: its port, the certificate and the name that verify it, and its reading.

The calls are made to the test server of `desk.py` over TLS, to a socket that never reads what it
is sent, and to none, where each connection is recorded. What comes back from a server is in
`test_server.py`.
"""

import asyncio
import shutil
import socket
import ssl
import subprocess
from collections.abc import Iterator
from pathlib import Path
from typing import NoReturn

import pytest
from desk import Desk, answered, beat, serving

from kinegraph import server
from kinegraph.describe import Context
from kinegraph.problem import Class
from kinegraph.runs.calls import BeatReply, BeatVerdict, SettleReplyVerdict, SettleResult
from kinegraph.server import Answered, Refused, Server


def certified(folder: Path, name: str) -> Iterator[tuple[Desk, Path]]:
    """Serves a test server over TLS whose certificate, made for the test, names the name given.

    No system holds the certificate, and the name is written as `subjectAltName` writes it.
    """
    openssl = shutil.which("openssl")
    assert openssl is not None
    key, certificate = folder / "key.pem", folder / "certificate.pem"
    subprocess.run(
        [
            *(openssl, "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1"),
            *("-nodes", "-subj", "/CN=localhost", "-addext", f"subjectAltName={name}"),
            *("-days", "1", "-keyout", str(key), "-out", str(certificate)),
        ],
        check=True,
        capture_output=True,
    )
    tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    tls.load_cert_chain(certificate, key)
    for made in serving(tls):
        yield made, certificate


@pytest.fixture
def local(tmp_path: Path) -> Iterator[tuple[Desk, Path]]:
    """A test server over TLS, whose certificate names the address at which it is asked."""
    yield from certified(tmp_path, "IP:127.0.0.1")


@pytest.fixture
def elsewhere(tmp_path: Path) -> Iterator[tuple[Desk, Path]]:
    """A test server over TLS, whose certificate names another host alone."""
    yield from certified(tmp_path, "DNS:elsewhere.test")


def test_an_https_server_is_verified_against_this_machines_certificates(
    local: tuple[Desk, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """An `https://` server is asked only where its certificate is verified, by the machine's own.

    Scenario: a server over TLS is beaten for with the machine's certificates, and then with
    `SSL_CERT_FILE` naming its certificate.

    Expected behavior:
    - the first is refused as `refused`'s `server_unverified`, whose fix names `SSL_CERT_FILE`;
    - the server is asked nothing for it;
    - the second is answered.
    """
    desk, certificate = local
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


def test_a_trusted_certificate_of_another_name_is_not_verified(
    elsewhere: tuple[Desk, Path], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A certificate verifies a server only where it names the host that is asked.

    Scenario: a server over TLS whose certificate, which `SSL_CERT_FILE` names, names another host
    alone is beaten for at `127.0.0.1`.

    Expected behavior:
    - the call is refused as `refused`'s `server_unverified`;
    - the server is asked nothing.
    """
    desk, certificate = elsewhere
    desk.replies.append(answered(200, {"verdict": "go_on"}))
    monkeypatch.setenv("SSL_CERT_FILE", str(certificate))

    refused = beat(Server.told(desk.address, "shop", {}))

    assert isinstance(refused, Refused)
    assert (refused.code, refused.reason) == (Class.refused, "server_unverified")
    assert desk.asked == []


@pytest.mark.parametrize(
    ("address", "asked"),
    [
        pytest.param("https://a.b", ("a.b", 443, True), id="https"),
        pytest.param("http://a.b", ("a.b", 80, False), id="http"),
        pytest.param("http://a.b:8080", ("a.b", 8080, False), id="port"),
    ],
)
def test_an_address_with_no_port_asks_its_schemes_own(
    address: str, asked: tuple[str, int, bool], monkeypatch: pytest.MonkeyPatch
) -> None:
    """A server whose address names no port is asked at its scheme's own, and over TLS for `https`.

    Scenario: a beat is asked of an `https://` address and an `http://` one that name no port,
    and of one that names its port, where each connection is recorded and refused.

    Expected behavior:
    - each connects to its host, at 443 over TLS, at 80 without, and at the port named;
    - each call is refused as `server_unreachable`.
    """
    connected: list[tuple[str, int, bool]] = []

    async def connect(host: str, port: int, **options: object) -> NoReturn:
        connected.append((host, port, options.get("ssl") is not None))
        raise ConnectionRefusedError

    monkeypatch.setattr(asyncio, "open_connection", connect)

    refused = beat(Server.told(address, "shop", {}))

    assert connected == [asked]
    assert isinstance(refused, Refused)
    assert refused.reason == "server_unreachable"


@pytest.fixture
def deaf() -> Iterator[str]:
    """A socket on this machine that takes a connection and never reads it, for the test's length.

    Yields the address at which it is asked. The system takes the connection into the socket's
    queue, which no one accepts, so nothing waits on it where the test ends.
    """
    with socket.create_server(("127.0.0.1", 0)) as listener:
        yield f"http://127.0.0.1:{listener.getsockname()[1]}"


def test_a_call_to_a_server_that_does_not_read_ends_within_its_bound(
    deaf: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    """A call whose body the server never reads ends when no reply has come within its bound.

    Scenario: with the bound made a fifth of a second, a settle of a text of 16 MB is asked of a
    server that never reads it. The size passes what the two ends of a connection hold between
    them unread: Linux, where the checks run, lets them hold up to about 10 MiB. A body held whole
    would leave nothing unsent, and a call that waited to close its connection would end too.

    Expected behavior:
    - the call is refused as `server_unreachable`, saying how long it waited, within the test's
      own time.
    """
    monkeypatch.setattr(server, "_REPLY_SECONDS", 0.2)
    settle = SettleResult(protocol=1, key="k1", attempt=1, result="x" * 16_000_000)

    refused = asyncio.run(
        Server.told(deaf, "shop", {}).call(
            Context.runs, "settle", settle.written(), SettleReplyVerdict
        )
    )

    assert isinstance(refused, Refused)
    assert refused.reason == "server_unreachable"
    assert refused.details["why"] == "no reply came within 0.2 seconds"
