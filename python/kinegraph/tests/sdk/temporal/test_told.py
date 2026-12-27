# SPDX-License-Identifier: Apache-2.0
"""The tests of what a worker for the Temporal runner is told, and of what refuses its start.

Each reads `Told.read` with what the code names, the namespaces of the kinds carried, and the
variables given, and none reads this process's own variables.
"""

from pathlib import Path

import pytest
from shop import INVENTED
from temporalio.service import TLSConfig

from kinegraph.sdk.temporal.told import Named, Told
from kinegraph.server import NotStarted

# The variables of the rows that a worker reads (settings §2).
ADDRESS = "KINEGRAPH_RUNNER_TEMPORAL_ADDRESS"
NAMESPACE = "KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE"
TLS = "KINEGRAPH_RUNNER_TEMPORAL_TLS"
CA = "KINEGRAPH_RUNNER_TEMPORAL_CA"
KEY = "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE"

# What a refusal says each row takes, and what a file named where TLS is `false` is to be.
HOST_AND_PORT = "a host and a port, as `127.0.0.1:7233`"
OFF = "no file where TLS is `false`"
SPACE = (
    "a space's name: groups of lower-case letters and digits, joined by single hyphens or "
    "underscores, 63 characters at most"
)
QUEUE = (
    "a queue's name: a text of one character or more that holds no `{` or `}` but in `{space}`, "
    "which stands for the job's space"
)


def told(
    named: Named | None = None,
    environ: dict[str, str] | None = None,
    namespaces: tuple[str, ...] = ("shop",),
) -> Told:
    """Returns what a worker that carries kinds of the namespaces given is told.

    It is told no variable but those given.
    """
    return Told.read(named or Named(), set(namespaces), environ or {})


def files(folder: Path) -> tuple[Path, Path]:
    """Writes a file of certificates and a file of the API key in a folder, and returns them."""
    ca, key = folder / "ca.pem", folder / "key"
    ca.write_bytes(b"the certificates")
    key.write_text(f"  {INVENTED}\n", encoding="utf-8")
    return ca, key


def test_each_row_has_its_default_where_nothing_is_told() -> None:
    """A worker told only Temporal's address takes each other row's default (settings §2).

    Scenario: the address alone is told, by its variable.

    Expected behavior:
    - the Temporal namespace is `default`, TLS is off, and no API key is sent;
    - the worker asks on the queue of its kinds' namespace, by the namespace's own name.
    """
    read = told(environ={ADDRESS: "127.0.0.1:7233"})

    assert read == Told("127.0.0.1:7233", "default", tls=False, api_key=None, queues=("shop",))


def test_each_row_is_read_from_its_variable(tmp_path: Path) -> None:
    """A worker reads each of the five rows from its variable.

    Scenario: each of the five variables is set, with TLS on.

    Expected behavior:
    - the worker reaches Temporal at the address, in the Temporal namespace, over TLS verified
      against the file of certificates, with the API key that its file holds, read once and
      without the white space around it.
    """
    ca, key = files(tmp_path)
    environ = {
        ADDRESS: "t.example:7233",
        NAMESPACE: "prod",
        TLS: "true",
        CA: str(ca),
        KEY: str(key),
    }

    read = told(environ=environ)

    tls = TLSConfig(server_root_ca_cert=b"the certificates")
    assert read == Told("t.example:7233", "prod", tls=tls, api_key=INVENTED, queues=("shop",))


def test_what_the_code_names_wins_over_the_variable_which_is_then_not_read(tmp_path: Path) -> None:
    """What the code names wins over a row's variable, which is not read then.

    Scenario: each variable holds what its row does not take, and the code names each row.

    Expected behavior:
    - the worker is told what the code named, and is not refused.
    """
    ca, key = files(tmp_path)
    named = Named(
        address="[::1]:7233", temporal_namespace="prod", tls=True, ca=ca, api_key_file=key
    )
    environ = {ADDRESS: "no", NAMESPACE: "", TLS: "yes", CA: "", KEY: ""}

    read = told(named, environ=environ)

    tls = TLSConfig(server_root_ca_cert=b"the certificates")
    assert read == Told("[::1]:7233", "prod", tls=tls, api_key=INVENTED, queues=("shop",))


def test_tls_without_a_file_of_certificates_verifies_by_this_machine_s_own() -> None:
    """With TLS on and no file of certificates, Temporal is verified by this machine's own.

    Scenario: TLS is on, and no file is told.

    Expected behavior:
    - the worker speaks TLS, with nothing in place of the system's certificates.
    """
    read = told(environ={ADDRESS: "127.0.0.1:7233", TLS: "true"})

    assert read.tls is True


@pytest.mark.parametrize(
    "address",
    [
        "localhost",
        "localhost:0",
        "localhost:07233",
        "localhost:65536",
        "-host:7233",
        "a" * 64 + ":7233",
        ".".join(["a" * 63] * 3 + ["a" * 62]) + ":7233",
        "[::1]",
        "[::g]:7233",
        "[fe80::1%eth0]:7233",
        "http://localhost:7233",
        "\udcff:7233",
    ],
)
def test_a_variable_that_its_row_does_not_take_refuses_the_start(address: str) -> None:
    """A variable that holds what its row does not take refuses the start as `invalid_variable`.

    Scenario: Temporal's address is told as no host and port: with no port, a port of none, with
    a leading zero or past the last, a host that opens with a hyphen, a label of 64 characters, a
    host of 254, an IPv6 address with no port, that is none, or with a zone, an address with a
    scheme, or bytes that are not UTF-8.

    Expected behavior:
    - the start is refused as `invalid_variable`, naming the variable and what it takes.
    """
    with pytest.raises(NotStarted) as refused:
        told(environ={ADDRESS: address})

    assert refused.value.reason == "invalid_variable"
    assert refused.value.details == {"variable": ADDRESS, "expected": HOST_AND_PORT}


@pytest.mark.parametrize(
    ("variable", "given", "takes"),
    [
        (NAMESPACE, "", "a text of one character or more"),
        (NAMESPACE, "\udcff", "a text of one character or more"),
        (TLS, "yes", "`true` or `false`"),
        (CA, "", "a path"),
        (KEY, "", "a path"),
    ],
)
def test_each_other_row_refuses_a_variable_that_it_does_not_take(
    variable: str, given: str, takes: str
) -> None:
    """Each row's variable is refused where it holds what the row does not take.

    Scenario: the Temporal namespace is empty, or of a byte that is not UTF-8, TLS is neither
    `true` nor `false`, or a file's path is empty.

    Expected behavior:
    - the start is refused as `invalid_variable`, naming the variable and what its row takes.
    """
    with pytest.raises(NotStarted) as refused:
        told(environ={ADDRESS: "127.0.0.1:7233", variable: given})

    assert refused.value.reason == "invalid_variable"
    assert refused.value.details == {"variable": variable, "expected": takes}


@pytest.mark.parametrize(("variable", "argument"), [(CA, "ca"), (KEY, "api_key_file")])
def test_a_file_where_tls_is_off_refuses_the_start(
    tmp_path: Path, variable: str, argument: str
) -> None:
    """A file of certificates or of the API key where TLS is `false` refuses the start.

    Scenario: TLS is left off, and the file is told by its variable, or named by the code; and
    the code names TLS as `False`, and the file is told by its variable.

    Expected behavior:
    - by the variable, the start is refused as `invalid_variable` of the variable;
    - by the code, as `invalid_argument` of the argument;
    - each says what the file is to be where TLS is `false`, and how to mend it: where the code
      named TLS, by naming it as `True`, since TLS's variable is then not read.
    """
    file = files(tmp_path)[0]

    with pytest.raises(NotStarted) as by_variable:
        told(environ={ADDRESS: "127.0.0.1:7233", variable: str(file)})
    with pytest.raises(NotStarted) as named_off:
        told(Named(address="127.0.0.1:7233", tls=False), environ={variable: str(file)})
    named = (
        Named(address="127.0.0.1:7233", ca=file)
        if argument == "ca"
        else Named(address="127.0.0.1:7233", api_key_file=file)
    )
    with pytest.raises(NotStarted) as by_code:
        told(named)

    assert by_variable.value.reason == "invalid_variable"
    assert by_variable.value.details == {"variable": variable, "expected": OFF}
    assert str(by_variable.value).startswith(f"unset {variable}, or set {TLS} to `true`: ")
    assert named_off.value.details == {"variable": variable, "expected": OFF}
    assert str(named_off.value).startswith(f"unset {variable}, or name `tls` as `True`: ")
    assert by_code.value.reason == "invalid_argument"
    assert by_code.value.details == {"argument": argument, "expected": OFF}
    assert str(by_code.value).startswith(f"drop `{argument}`, or name `tls` as `True`: ")


def test_a_file_of_certificates_that_cannot_be_read_refuses_the_start(tmp_path: Path) -> None:
    """A file of certificates that the worker cannot read refuses the start (settings §4).

    Scenario: TLS is on, and the file of certificates that is told is not there, by its
    variable, or by the code.

    Expected behavior:
    - by the variable, the start is refused as `invalid_variable`, and by the code as
      `invalid_argument`, each saying that the file is one of certificates that this machine
      reads.
    """
    gone = tmp_path / "gone.pem"
    expected = "a file of certificates that this machine reads"

    with pytest.raises(NotStarted) as by_variable:
        told(environ={ADDRESS: "127.0.0.1:7233", TLS: "true", CA: str(gone)})
    with pytest.raises(NotStarted) as by_code:
        told(Named(address="127.0.0.1:7233", tls=True, ca=gone))

    assert (by_variable.value.reason, by_variable.value.details) == (
        "invalid_variable",
        {"variable": CA, "expected": expected},
    )
    assert (by_code.value.reason, by_code.value.details) == (
        "invalid_argument",
        {"argument": "ca", "expected": expected},
    )


@pytest.mark.parametrize(
    ("content", "why"), [(None, "unreadable"), (b"", "empty"), (b"two words", "white_space")]
)
def test_a_file_of_the_api_key_that_holds_no_credential_refuses_the_start(
    tmp_path: Path, content: bytes | None, why: str
) -> None:
    """A file of the API key that cannot be read, or holds no credential, refuses the start.

    Scenario: TLS is on, and the file of the API key is not there, is empty, or holds white
    space inside.

    Expected behavior:
    - the start is refused as `credential_unusable`, of a file, saying why, and never the key;
    - its details say why by the reason's word: `unreadable`, `empty` and `white_space`.
    """
    key = tmp_path / "key"
    if content is not None:
        key.write_bytes(content)

    with pytest.raises(NotStarted) as refused:
        told(environ={ADDRESS: "127.0.0.1:7233", TLS: "true", KEY: str(key)})

    assert refused.value.reason == "credential_unusable"
    assert refused.value.details == {"source": "file", "why": why}
    assert "two" not in str(refused.value)


def test_no_address_refuses_the_start_and_says_both_ways_of_giving_one() -> None:
    """A worker told no address of Temporal does not start: the Temporal runner has none.

    Scenario: neither the code nor the variable gives the address.

    Expected behavior:
    - the start is refused as `invalid_argument` of `address`;
    - its message names the argument and the variable.
    """
    with pytest.raises(NotStarted) as refused:
        told()

    assert refused.value.reason == "invalid_argument"
    assert refused.value.details == {"argument": "address", "expected": HOST_AND_PORT}
    assert "`address`" in str(refused.value)
    assert ADDRESS in str(refused.value)


@pytest.mark.parametrize(
    ("named", "argument", "expected"),
    [
        (Named(address="localhost"), "address", HOST_AND_PORT),
        (Named(address="[fe80::1%eth0]:7233"), "address", HOST_AND_PORT),
        (Named(temporal_namespace=""), "temporal_namespace", "a text of one character or more"),
        (
            Named(queues={"Shop": "q"}),
            "queues",
            "a namespace of kinds: a lower-case letter, then lower-case letters, digits and `_`",
        ),
        (Named(queues={"shop": "q{"}), "queues", QUEUE),
        (Named(queues={"shop": "{spaces}"}), "queues", QUEUE),
        (Named(queues={"shop": ""}), "queues", QUEUE),
        (Named(queues={"shop": "{space}"}, space="a--b"), "space", SPACE),
    ],
)
def test_what_the_code_names_that_its_row_does_not_take_refuses_the_start(
    named: Named, argument: str, expected: str
) -> None:
    """What the code names is refused as `invalid_argument` where its row does not take it.

    Scenario: the code names no host and port, or an IPv6 address with a zone, an empty Temporal
    namespace, a key of the queues that is no namespace of kinds, a queue's name with a brace but
    in `{space}`, or empty, or a space that is no space's name for a queue that holds `{space}`.

    Expected behavior:
    - the start is refused as `invalid_argument`, naming the argument and what it takes.
    """
    given = Named(address="127.0.0.1:7233")
    given.update(named)

    with pytest.raises(NotStarted) as refused:
        told(given)

    assert refused.value.reason == "invalid_argument"
    assert refused.value.details == {"argument": argument, "expected": expected}


def test_a_variable_refuses_the_start_before_what_the_code_names() -> None:
    """A refused variable is said before a refused argument, in the command line's order.

    Scenario: the Temporal namespace's variable is empty, and the code names no host and port.

    Expected behavior:
    - the start is refused as `invalid_variable` of the namespace's variable.
    """
    with pytest.raises(NotStarted) as refused:
        told(Named(address="localhost"), environ={NAMESPACE: ""})

    assert (refused.value.reason, refused.value.details["variable"]) == (
        "invalid_variable",
        NAMESPACE,
    )


@pytest.mark.parametrize(
    ("named", "keyed", "reason"),
    [
        pytest.param(Named(), False, "invalid_argument", id="no-address-before-no-space"),
        pytest.param(
            Named(address="127.0.0.1:7233", tls=True), True, "no_space", id="no-space-before-key"
        ),
    ],
)
def test_each_refusal_of_the_start_comes_in_the_command_line_s_order(
    tmp_path: Path, named: Named, *, keyed: bool, reason: str
) -> None:
    """Of two refusals, the one that comes first in the command line's order is said.

    Scenario: a queue's name holds `{space}` and no space is told; and the address is not told
    either, or the file of the API key that is told with TLS on is empty.

    Expected behavior:
    - with no address, the start is refused as `invalid_argument`, before `no_space`;
    - with an empty file of the API key, as `no_space`, before `credential_unusable`.
    """
    key = tmp_path / "key"
    key.write_bytes(b"")
    given = Named(queues={"shop": "shop-{space}"})
    given.update(named)

    with pytest.raises(NotStarted) as refused:
        told(given, environ={KEY: str(key)} if keyed else {})

    assert refused.value.reason == reason


def test_each_namespace_has_its_queue_and_a_queue_is_asked_on_once() -> None:
    """Each namespace of the kinds carried has its own queue, or the one that the code names.

    Scenario: the worker carries kinds of `shop`, `desk` and `till`; the code names `orders` for
    `shop`, `orders` for `till`, and a queue for `bank`, which it does not carry.

    Expected behavior:
    - the worker asks on `desk` and `orders`, each once, and says nothing of `bank`.
    """
    named = Named(
        address="127.0.0.1:7233", queues={"shop": "orders", "till": "orders", "bank": "b"}
    )

    read = told(named, namespaces=("shop", "desk", "till"))

    assert read.queues == ("desk", "orders")


@pytest.mark.parametrize(
    ("space", "environ", "queue"),
    [
        (None, {"KINEGRAPH_SPACE": "team-a"}, "shop-team-a"),
        ("team_b", {"KINEGRAPH_SPACE": "Team"}, "shop-team_b"),
    ],
)
def test_a_queue_that_holds_the_space_is_named_for_the_space_told(
    space: str | None, environ: dict[str, str], queue: str
) -> None:
    """A queue's name that holds `{space}` holds the space that the worker is told there.

    Scenario: the queue of `shop` is `shop-{space}`, and the space is told by its variable, or
    named by the code, which wins over a variable that holds no space's name.

    Expected behavior:
    - the worker asks on the queue with the space's name in it.
    """
    named = Named(address="127.0.0.1:7233", queues={"shop": "shop-{space}"}, space=space)

    read = told(named, environ=environ)

    assert read.queues == (queue,)


@pytest.mark.parametrize(
    ("environ", "reason", "details"),
    [
        ({}, "no_space", {}),
        (
            {"KINEGRAPH_SPACE": "Team"},
            "invalid_variable",
            {"variable": "KINEGRAPH_SPACE", "expected": SPACE},
        ),
        (
            {"KINEGRAPH_SPACE": "a" * 64},
            "invalid_variable",
            {"variable": "KINEGRAPH_SPACE", "expected": SPACE},
        ),
        (
            {"KINEGRAPH_SPACE": ""},
            "invalid_variable",
            {"variable": "KINEGRAPH_SPACE", "expected": SPACE},
        ),
    ],
)
def test_a_queue_that_holds_the_space_needs_a_space_s_name(
    environ: dict[str, str], reason: str, details: dict[str, str]
) -> None:
    """A worker whose queue's name holds `{space}` does not start with no space's name.

    Scenario: the queue of `shop` is `shop-{space}`, the code names no space, and the variable
    holds none, a name with an upper-case letter, one of 64 characters, or an empty one.

    Expected behavior:
    - with none, the start is refused as `no_space`;
    - with one that is no space's name, as `invalid_variable` of `KINEGRAPH_SPACE`, saying how
      a space's name is written (principals §1).
    """
    named = Named(address="127.0.0.1:7233", queues={"shop": "shop-{space}"})

    with pytest.raises(NotStarted) as refused:
        told(named, environ=environ)

    assert (refused.value.reason, refused.value.details) == (reason, details)


@pytest.mark.parametrize("space", ["Not A Space", None])
def test_the_space_is_not_read_where_no_queue_holds_it(space: str | None) -> None:
    """Where no queue's name holds `{space}`, nothing of the space is read.

    Scenario: the worker's queues hold no `{space}`, and the variable holds no space's name; the
    code names no space's name either, or names none.

    Expected behavior:
    - the worker starts, and asks on the namespace's queue.
    """
    named = Named(address="127.0.0.1:7233", space=space)

    read = told(named, environ={"KINEGRAPH_SPACE": "Not A Space"})

    assert read.queues == ("shop",)
