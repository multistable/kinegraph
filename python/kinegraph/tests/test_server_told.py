# SPDX-License-Identifier: Apache-2.0
"""What a worker is told: its server, its space and its credential, and the refusals of a start.

How a call is made with them is in `test_server.py`.
"""

from pathlib import Path

import pytest

from kinegraph.server import NotStarted, Server

CREDENTIAL_FILE = "KINEGRAPH_CREDENTIAL_FILE"


def test_a_worker_told_nothing_asks_the_development_server_with_no_credential() -> None:
    """Where neither the code nor a variable names a server or a credential, none is presented.

    Scenario: a worker is told its space alone, by its variable.

    Expected behavior:
    - it asks the address where a server in development listens;
    - it asks in that space;
    - it has no credential to present.
    """
    told = Server.told(None, None, {"KINEGRAPH_SPACE": "shop"})

    assert told.address == "http://127.0.0.1:5463"
    assert told.space == "shop"
    assert told.credential() is None


def test_what_the_code_names_wins_over_its_variable_which_is_not_read() -> None:
    """The server and the space that the code names win over their variables, as options do.

    Scenario: the code names a server and a space, and the variables name others, the server's
    one that is no address.

    Expected behavior:
    - the worker asks the code's server, in the code's space;
    - the variable's address refuses nothing, as it is not read.
    """
    environ = {"KINEGRAPH_SERVER": "not an address", "KINEGRAPH_SPACE": "other"}

    told = Server.told("https://kinegraph.example", "shop", environ)

    assert (told.address, told.space) == ("https://kinegraph.example", "shop")


@pytest.mark.parametrize(
    "address",
    ["http://127.0.0.1:5463", "https://kinegraph.example", "http://[::1]:5463", "http://a.b/"],
)
def test_an_address_of_a_scheme_a_host_and_a_port_is_taken(address: str) -> None:
    """An address is `http://` or `https://`, a host, and a port where it is not the scheme's own.

    Scenario: a worker is told each of four addresses: a port, none, a host of IPv6, and a `/`.

    Expected behavior:
    - each is taken as it is written.
    """
    assert Server.told(address, "shop", {}).address == address


@pytest.mark.parametrize(
    "address",
    [
        pytest.param("ftp://a.b", id="scheme"),
        pytest.param("http://", id="no-host"),
        pytest.param("http://a_b", id="host-form"),
        pytest.param("http://u@a.b", id="user"),
        pytest.param("http://a.b:99999", id="port"),
        pytest.param("http://a.b/v1", id="path"),
        pytest.param("http://a.b?q=1", id="query"),
        pytest.param("http://a.b#f", id="fragment"),
    ],
)
def test_an_address_of_anything_more_or_less_is_refused(address: str) -> None:
    """What is not a scheme, a host and a port alone is no server's address.

    Scenario: the code names each address that holds one thing that an address may not.

    Expected behavior:
    - the start is refused as `invalid_argument`, saying how an address is written.
    """
    with pytest.raises(NotStarted, match="no server's address: name `http://` or") as refused:
        Server.told(address, "shop", {})

    assert refused.value.reason == "invalid_argument"


@pytest.mark.parametrize(
    ("named", "environ", "reason", "said"),
    [
        pytest.param(
            None,
            {"KINEGRAPH_SERVER": "ftp://a.b"},
            "invalid_variable",
            "KINEGRAPH_SERVER holds no server's address: set it to `http://`",
            id="server-variable",
        ),
        pytest.param(
            None,
            {"KINEGRAPH_CREDENTIAL": "c", CREDENTIAL_FILE: "c.txt"},
            "invalid_variable",
            "KINEGRAPH_CREDENTIAL and KINEGRAPH_CREDENTIAL_FILE are both set: unset one",
            id="both-credentials",
        ),
        pytest.param(
            "ftp://a.b",
            {"KINEGRAPH_SERVER": "ftp://a.b"},
            "invalid_argument",
            "the server that the code names",
            id="variable-not-read",
        ),
        pytest.param(
            None,
            {"KINEGRAPH_SPACE": ""},
            "no_space",
            "no space is named: set KINEGRAPH_SPACE",
            id="no-space",
        ),
    ],
)
def test_a_worker_that_a_leaf_would_refuse_does_not_start(
    named: str | None, environ: dict[str, str], reason: str, said: str
) -> None:
    """A worker does not start where what it is told would refuse a leaf, and says what to set.

    Scenario: a worker is told a server's variable that is no address, both of the credential's
    variables, a server in the code that is no address beside a variable that would be refused,
    and an empty space, each with no space named, which would also refuse it.

    Expected behavior:
    - the start is refused with the command line's reason, the first of its order that holds;
    - the message says which variable, or what the code names, and what to set.
    """
    with pytest.raises(NotStarted, match=said) as refused:
        Server.told(named, None, {"KINEGRAPH_CREDENTIAL": " ", **environ})

    assert refused.value.reason == reason


@pytest.mark.parametrize(
    ("credential", "said"),
    [
        pytest.param(" \n", "it is empty", id="empty"),
        pytest.param("s3cr3t" * 1366, "it is longer than 8 KiB", id="long"),
        pytest.param("s3cr3t s3cr3t", "it holds white space inside", id="white-space"),
        pytest.param("s3cr3t\x7f", "it holds a control character", id="control"),
    ],
)
def test_what_is_no_credential_does_not_start_a_worker(
    credential: str, said: str, tmp_path: Path
) -> None:
    """A credential is not empty, 8 KiB at most, and holds no white space inside and no control.

    Scenario: each credential that is none is given by its variable, and then in a file.

    Expected behavior:
    - each start is refused as `credential_unusable`, saying why and what to set;
    - the refusal holds nothing of what was read.
    """
    held = tmp_path / "credential"
    held.write_text(credential)

    variable = f"KINEGRAPH_CREDENTIAL holds no credential: {said}: set it to the credential"
    with pytest.raises(NotStarted, match=variable) as given:
        Server.told(None, "shop", {"KINEGRAPH_CREDENTIAL": credential})
    file = f"KINEGRAPH_CREDENTIAL_FILE names holds no credential: {said}: set {CREDENTIAL_FILE}"
    with pytest.raises(NotStarted, match=file) as named:
        Server.told(None, "shop", {CREDENTIAL_FILE: str(held)})

    assert (given.value.reason, named.value.reason) == ("credential_unusable",) * 2
    assert "s3cr3t" not in f"{given.value}{named.value}"


@pytest.mark.parametrize(
    ("content", "said"),
    [
        pytest.param(None, "cannot be read", id="missing"),
        pytest.param(b"\xff\xfe", "holds text that is not UTF-8", id="not-utf-8"),
    ],
)
def test_a_credential_file_that_cannot_be_read_does_not_start_a_worker(
    content: bytes | None, said: str, tmp_path: Path
) -> None:
    """The file that is to hold the credential must be read, as text.

    Scenario: the credential's file is missing, and then holds bytes that are not UTF-8.

    Expected behavior:
    - the start is refused as `credential_unusable`, naming the variable and what to set.
    """
    held = tmp_path / "credential"
    if content is not None:
        held.write_bytes(content)

    with pytest.raises(NotStarted, match=f"names {said}.*set KINEGRAPH_CREDENTIAL_FILE") as named:
        Server.told(None, "shop", {CREDENTIAL_FILE: str(held)})

    assert named.value.reason == "credential_unusable"


def test_the_credential_is_read_for_each_call_and_the_last_good_one_kept(tmp_path: Path) -> None:
    """A credential changed in its file is the next call's, and one that is none changes nothing.

    Scenario: the credential's file holds one credential of 8 KiB with a line feed after it, then
    another, then nothing, and then it is removed.

    Expected behavior:
    - the first is read without the white space around it;
    - the second is read when it is changed;
    - the second stays the one presented once the file holds none, and once it is gone.
    """
    held = tmp_path / "credential"
    first = "a" * 8192
    held.write_text(f"{first}\n")
    told = Server.told(None, "shop", {CREDENTIAL_FILE: str(held)})
    read = [told.credential()]
    held.write_text("second")
    read.append(told.credential())
    held.write_text("")
    read.append(told.credential())
    held.unlink()
    read.append(told.credential())

    assert read == [first, "second", "second", "second"]
