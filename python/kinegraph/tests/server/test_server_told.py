# SPDX-License-Identifier: Apache-2.0
"""What a worker is told: its server, its space and its credential, and the refusals of a start.

How a call is made with them is in `test_server.py`.
"""

from pathlib import Path

import pytest
from desk import CREDENTIAL_FILE

from kinegraph.server import Made, NotStarted, Server

# What the details of a refusal expect of a server's address, and of a space.
ADDRESS = (
    "`http://` or `https://`, a host, and a port where it is not the scheme's own, such as "
    "`http://127.0.0.1:5463`"
)
SPACE = "a space's name, of text that UTF-8 writes"

# The keys of each reason's details (command line §5).
KEYS = {
    "invalid_variable": {"variable", "expected"},
    "invalid_argument": {"argument", "expected"},
    "no_space": set[str](),
    "credential_unusable": {"source", "why"},
}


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
    one that is no address and the space's one of bytes that are not UTF-8.

    Expected behavior:
    - the worker asks the code's server, in the code's space;
    - neither variable refuses anything, as neither is read.
    """
    environ = {"KINEGRAPH_SERVER": "not an address", "KINEGRAPH_SPACE": "oth\udcffer"}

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
        pytest.param("http://a.b\n", id="line-feed-after"),
        pytest.param(" http://a.b", id="space-before"),
        pytest.param("http://a\t.b", id="tab-in-host"),
        pytest.param("http://a.b?", id="empty-query"),
        pytest.param("http://a.b#", id="empty-fragment"),
        pytest.param("http://[fe80::1%25eth0]:5463", id="ipv6-zone"),
        pytest.param("http://a.b:0", id="port-0"),
        pytest.param("http://[v1.x]:5463", id="bracketed-not-ipv6"),
        # Text before a bracket: `urlsplit` refuses it from 3.11.4, and before, the host's form.
        pytest.param("http://a[::1]:5463", id="text-before-a-bracket"),
    ],
)
def test_an_address_of_anything_more_or_less_is_refused(address: str) -> None:
    """What is not a scheme, a host and a port alone is no server's address.

    Scenario: the code names each address that holds one thing that an address may not, among them
    white space or a control character after, before and inside, an empty query and an empty
    fragment, an IPv6 host with a zone, the port 0, a bracketed host that is no IPv6 address, and
    text before a bracketed host.

    Expected behavior:
    - the start is refused as `invalid_argument`, whose details name the server, and say how an
      address is written;
    - the message says that what the code names is no address, and how to write one.
    """
    with pytest.raises(NotStarted) as refused:
        Server.told(address, "shop", {})

    assert refused.value.reason == "invalid_argument"
    assert refused.value.details == {"argument": "server", "expected": ADDRESS}
    assert "the server that the code names is no server's address: name `http://` or" in str(
        refused.value
    )


@pytest.mark.parametrize(
    ("code", "environ", "reason", "details", "said"),
    [
        pytest.param(
            (None, None),
            {"KINEGRAPH_SERVER": "ftp://a.b"},
            "invalid_variable",
            {"variable": "KINEGRAPH_SERVER", "expected": ADDRESS},
            "KINEGRAPH_SERVER holds no server's address: set it to `http://`",
            id="server-variable",
        ),
        pytest.param(
            (None, None),
            {"KINEGRAPH_SERVER": ""},
            "invalid_variable",
            {"variable": "KINEGRAPH_SERVER", "expected": ADDRESS},
            "KINEGRAPH_SERVER holds no server's address: set it to `http://`",
            id="server-variable-empty",
        ),
        pytest.param(
            (None, None),
            {"KINEGRAPH_CREDENTIAL": "c", CREDENTIAL_FILE: "c.txt"},
            "invalid_variable",
            {
                "variable": "KINEGRAPH_CREDENTIAL_FILE",
                "expected": "no value where KINEGRAPH_CREDENTIAL is set",
            },
            "KINEGRAPH_CREDENTIAL and KINEGRAPH_CREDENTIAL_FILE are both set: unset one",
            id="both-credentials",
        ),
        pytest.param(
            (None, None),
            {"KINEGRAPH_SPACE": "sh\udcffop"},
            "invalid_variable",
            {"variable": "KINEGRAPH_SPACE", "expected": SPACE},
            f"KINEGRAPH_SPACE holds bytes that are not UTF-8: set it to {SPACE}",
            id="space-variable-not-utf-8",
        ),
        pytest.param(
            ("ftp://a.b", None),
            {"KINEGRAPH_SERVER": "ftp://a.b"},
            "invalid_argument",
            {"argument": "server", "expected": ADDRESS},
            "the server that the code names is no server's address: name `http://`",
            id="variable-not-read",
        ),
        pytest.param(
            (None, "sh\udcffop"),
            {"KINEGRAPH_SPACE": "sh\udcffop"},
            "invalid_argument",
            {"argument": "space", "expected": SPACE},
            f"the space that the code names holds what UTF-8 does not write: name {SPACE}",
            id="space-not-utf-8",
        ),
        pytest.param(
            (None, None),
            {"KINEGRAPH_SPACE": ""},
            "no_space",
            {},
            "no space is named: set KINEGRAPH_SPACE",
            id="no-space",
        ),
    ],
)
def test_a_worker_that_a_leaf_would_refuse_does_not_start(
    code: tuple[str | None, str | None],
    environ: dict[str, str],
    reason: str,
    details: dict[str, str],
    said: str,
) -> None:
    """A worker does not start where what it is told would refuse a leaf, and says what is wrong.

    Scenario: a worker is told a server's variable that is no address, and one that is empty, both
    of the credential's variables, a space's variable whose bytes are not UTF-8, a server in the
    code that is no address beside a variable that would be refused, a space in the code that UTF-8
    cannot write beside such a variable, and an empty space, each with a credential that would
    also refuse it.

    Expected behavior:
    - the start is refused with the command line's reason, the first of its order that holds;
    - its details hold the reason's keys: they name the variable, or what the code names, and say
      what is expected there;
    - the message says which variable, or what the code names, and what to set.
    """
    with pytest.raises(NotStarted) as refused:
        Server.told(*code, {"KINEGRAPH_CREDENTIAL": " ", **environ})

    assert refused.value.reason == reason
    assert set(refused.value.details) == KEYS[reason]
    assert refused.value.details == details
    assert said in str(refused.value)


@pytest.mark.parametrize(
    ("credential", "said"),
    [
        pytest.param(" \n", "it is empty", id="empty"),
        pytest.param("s3cr3t" * 1365 + "s3c", "it is longer than 8 KiB", id="long"),
        pytest.param(
            "s3cr3t " + "s3cr3t" * 1364 + "s3", "it is longer than 8 KiB", id="long-and-spaced"
        ),
        pytest.param("s3cr3t s3cr3t", "it holds white space inside", id="white-space"),
        pytest.param("s3cr3t\x1cs3cr3t", "it holds white space inside", id="separator"),
        pytest.param("s3cr3t\x7f", "it holds a control character", id="control"),
    ],
)
def test_what_is_no_credential_does_not_start_a_worker(
    credential: str, said: str, tmp_path: Path
) -> None:
    """A credential is not empty, 8 KiB at most, and holds no white space inside and no control.

    Scenario: each credential that is none is given by its variable, and then in a file: an empty
    one, one of 8,193 bytes, which is one byte past 8 KiB, one of 8,193 bytes that holds a space
    too, one with white space inside, one with the separator U+001C inside, which Python's
    `str.isspace` takes as white space, and one with a control character.

    Expected behavior:
    - each start is refused as `credential_unusable`, whose details say where it was read, and
      why it is none: the long one that holds a space as too long, since the length is judged
      first, and the one with U+001C as holding white space inside;
    - the message names the variable, says why, and says what to set;
    - the refusal holds nothing of what was read.
    """
    held = tmp_path / "credential"
    held.write_text(credential)

    with pytest.raises(NotStarted) as given:
        Server.told(None, "shop", {"KINEGRAPH_CREDENTIAL": credential})
    with pytest.raises(NotStarted) as named:
        Server.told(None, "shop", {CREDENTIAL_FILE: str(held)})

    assert (given.value.reason, named.value.reason) == ("credential_unusable",) * 2
    why = f"holds no credential: {said}"
    assert given.value.details == {"source": "variable", "why": why}
    assert named.value.details == {"source": "file", "why": why}
    assert f"KINEGRAPH_CREDENTIAL {why}: set it to the credential" in str(given.value)
    assert f"{CREDENTIAL_FILE} names {why}: set {CREDENTIAL_FILE}" in str(named.value)
    assert "s3cr3t" not in f"{given.value}{named.value}"


def test_the_white_space_around_a_credential_is_left_out_the_separators_among_it() -> None:
    """The white space around a credential is left out, the four separators among it.

    Scenario: a worker is told by its variable a credential with a space, U+001C and U+001D
    before it, and a line feed, U+001E and U+001F after it.

    Expected behavior:
    - it starts, and presents the credential alone.
    """
    given = "\x1c\x1d s3cr3t\n\x1e\x1f"

    separated = Server.told(None, "shop", {"KINEGRAPH_CREDENTIAL": given})

    assert separated.credential() == "s3cr3t"


def test_a_credential_file_that_cannot_be_read_does_not_start_a_worker(tmp_path: Path) -> None:
    """The file that is to hold the credential must be read.

    Scenario: the credential's file is missing.

    Expected behavior:
    - the start is refused as `credential_unusable`, whose details say that the file cannot be
      read;
    - the message names the variable and what to set.
    """
    with pytest.raises(NotStarted) as named:
        Server.told(None, "shop", {CREDENTIAL_FILE: str(tmp_path / "credential")})

    assert str(named.value).startswith("the file that KINEGRAPH_CREDENTIAL_FILE names cannot be")
    assert str(named.value).endswith(
        f"set {CREDENTIAL_FILE} to a file that holds the credential alone"
    )
    assert named.value.reason == "credential_unusable"
    assert named.value.details["source"] == "file"
    assert str(named.value.details["why"]).startswith("cannot be read: ")


def test_a_credential_that_is_not_utf_8_does_not_start_a_worker_and_is_held_nowhere(
    tmp_path: Path,
) -> None:
    """A credential whose bytes are not UTF-8 refuses the start, and no error raised holds it.

    Scenario: a credential with a byte that is not UTF-8 is given by its variable, where Python
    holds the byte as a lone surrogate, and then in a file.

    Expected behavior:
    - each start is refused as `credential_unusable`, whose details say that it is not UTF-8;
    - the message names the variable, says why, and says what to set;
    - neither the refusal nor any error chained under it holds what was read.
    """
    held = tmp_path / "credential"
    held.write_bytes(b"s3cr3t\xff")

    with pytest.raises(NotStarted) as given:
        Server.told(None, "shop", {"KINEGRAPH_CREDENTIAL": "s3cr3t\udcff"})
    with pytest.raises(NotStarted) as named:
        Server.told(None, "shop", {CREDENTIAL_FILE: str(held)})

    why = "holds text that is not UTF-8"
    assert given.value.details == {"source": "variable", "why": why}
    assert named.value.details == {"source": "file", "why": why}
    assert f"KINEGRAPH_CREDENTIAL {why}: set it to the credential" in str(given.value)
    assert f"{CREDENTIAL_FILE} names {why}: set {CREDENTIAL_FILE}" in str(named.value)
    assert [
        chained for chained in chain(given.value, named.value) if "s3cr3t" in repr(chained)
    ] == []


def chain(*errors: BaseException) -> list[BaseException]:
    """Returns each error and every one chained under it, as its cause or as its context."""
    found: list[BaseException] = []
    waiting = list(errors)
    while waiting:
        error = waiting.pop()
        found.append(error)
        waiting += [under for under in (error.__cause__, error.__context__) if under is not None]
    return found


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


@pytest.mark.parametrize(
    ("made", "said"),
    [
        pytest.param(
            "worker",
            "no space is named: set KINEGRAPH_SPACE to the space whose jobs the worker takes, or "
            "name it where the worker is made",
            id="worker",
        ),
        pytest.param(
            "client",
            "no space is named: set KINEGRAPH_SPACE to the space whose runs the client starts and "
            "reads, or name it where it is made",
            id="client",
        ),
    ],
)
def test_the_refusal_for_no_space_names_the_space_of_what_is_told(made: Made, said: str) -> None:
    """The refusal for no space says which space to name: a worker's, or a client's.

    Scenario: a worker, then a client of the runs, is told no space, by neither the code nor the
    variable.

    Expected behavior:
    - each is refused as `no_space`, with no details;
    - the worker's refusal names the space whose jobs it takes, and the client's the space whose
      runs it starts and reads.
    """
    with pytest.raises(NotStarted) as refused:
        Server.told(None, None, {}, made)

    assert (refused.value.reason, refused.value.details) == ("no_space", {})
    assert str(refused.value) == said
