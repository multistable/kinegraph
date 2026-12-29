# SPDX-License-Identifier: Apache-2.0
"""The tests of the form of Temporal's address, as a worker for the Temporal runner reads it.

Each reads `Told.read` with the address told by its variable, and nothing else told.
"""

import pytest

from kinegraph.sdk.temporal.told import Named, Told
from kinegraph.server import NotStarted

ADDRESS = "KINEGRAPH_RUNNER_TEMPORAL_ADDRESS"


def refused(address: str) -> tuple[str, dict[str, str]]:
    """Returns the reason and the details of the refusal of a start that is told an address."""
    with pytest.raises(NotStarted) as met:
        Told.read(Named(), {"shop"}, {ADDRESS: address})
    return met.value.reason, dict(met.value.details)


# What each refusal of an address is.
NO_HOST_AND_PORT = (
    "invalid_variable",
    {"variable": ADDRESS, "expected": "a host and a port, as `127.0.0.1:7233`"},
)


@pytest.mark.parametrize(
    "address",
    [
        "localhost",
        "localhost:0",
        "localhost:07233",
        "localhost:65536",
        "localhost:7233/",
        ":7233",
        "-host:7233",
        "host-:7233",
        "a..b:7233",
        "a.example.:7233",
        "a_b:7233",
        "a" * 64 + ":7233",
        ".".join(["a" * 63] * 3 + ["a" * 62]) + ":7233",
        "[::1]",
        "[::1:7233",
        "[::g]:7233",
        "[fe80::1%eth0]:7233",
        "http://localhost:7233",
        "\udcff:7233",
    ],
)
def test_a_variable_that_its_row_does_not_take_refuses_the_start(address: str) -> None:
    """A variable that holds what its row does not take refuses the start as `invalid_variable`.

    Scenario: Temporal's address is told as no host and port: with no port, a port of none, with
    a leading zero or past the last, something after the port, no host, a host that opens or ends
    with a hyphen, one with an empty label, a dot at its end or a `_`, a label of 64 characters, a
    host of 254, an IPv6 address with no port, unclosed, that is none, or with a zone, an address
    with a scheme, or bytes that are not UTF-8.

    Expected behavior:
    - the start is refused as `invalid_variable`, naming the variable and what it takes.
    """
    assert refused(address) == NO_HOST_AND_PORT


@pytest.mark.parametrize(
    "address",
    [
        "a" * 63 + ":7233",
        ".".join(["a" * 63] * 3 + ["a" * 61]) + ":7233",
        "a-b.example:1",
        "[::1]:65535",
    ],
)
def test_a_host_and_port_at_the_edge_of_its_form_is_taken(address: str) -> None:
    """An address at the edge of its form is taken as it is written (settings §7).

    Scenario: Temporal's address is told with a label of 63 characters, a host of 253, a hyphen
    inside a label and the first port, and an IPv6 address in brackets and the last port.

    Expected behavior:
    - the worker is told each address as it was written.
    """
    assert Told.read(Named(), {"shop"}, {ADDRESS: address}).address == address


def test_a_host_that_ends_in_a_number_is_taken_only_as_an_ipv4_address_of_four_decimal_parts() -> (
    None
):
    """A host that ends in a number is taken only as an IPv4 address of four decimal parts.

    Scenario: Temporal's address is told with each host in turn, on the port 7233: eleven whose
    last label is digits alone, or `0x` or `0X` and hexadecimal digits or nothing, none of them an
    IPv4 address of four decimal parts; then two that are one, and four that end in no number.

    Expected behavior:
    - each of the first eleven refuses the start as `invalid_variable`;
    - each of the last six is told as it was written.
    """
    none = [
        "999.0.0.1",
        "10.0.0.256",
        "1.2.3.4.5",
        "1.2.3",
        "7",
        "01.2.3.4",
        "1.0x2",
        "example.0x1F",
        "example.0X1F",
        "example.0x",
        "example.123",
    ]
    taken = [
        "10.0.0.255",
        "0.0.0.0",  # noqa: S104 -- an address that is read, and nothing listens on it
        "temporal.example.com",
        "7a.example",
        "123.example",
        "example.1a",
    ]

    met = [refused(f"{host}:7233") for host in none]
    read = [Told.read(Named(), {"shop"}, {ADDRESS: f"{host}:7233"}) for host in taken]

    assert met == [NO_HOST_AND_PORT] * len(none)
    assert [each.address for each in read] == [f"{host}:7233" for host in taken]


def test_a_port_of_any_length_is_judged_and_never_raised() -> None:
    """A port of more digits than Python reads as a number is refused as any other past the last.

    Scenario: Temporal's address is told with a port of 5,000 digits, which Python's `int`
    refuses to read.

    Expected behavior:
    - the start is refused as `invalid_variable`.
    """
    assert refused("localhost:" + "1" * 5000) == NO_HOST_AND_PORT
