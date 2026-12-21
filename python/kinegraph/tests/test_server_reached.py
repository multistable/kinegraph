# SPDX-License-Identifier: Apache-2.0
"""How a server is reached: the machine's certificates that verify it.

The calls are made to the test server of `desk.py`, over TLS. What comes back from a server is in
`test_server.py`.
"""

import shutil
import ssl
import subprocess
from collections.abc import Iterator
from pathlib import Path

import pytest
from desk import Desk, answered, beat, serving

from kinegraph.problem import Class
from kinegraph.runs.calls import BeatReply, BeatVerdict
from kinegraph.server import Answered, Refused, Server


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
