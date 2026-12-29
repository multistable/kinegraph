# SPDX-License-Identifier: Apache-2.0
"""The tests of the two files that a worker for the Temporal runner is told, as a start finds them.

Each reads `Told.read`, as the tests of `test_told.py` do, with a file of certificates or a file of
the API key. What a try to connect reads of either, `test_connect.py` holds.
"""

import os
from pathlib import Path

import pytest

from kinegraph.sdk.temporal.told import Named, Told
from kinegraph.server import NotStarted

# The variables of the rows that these tests tell (settings §2).
ADDRESS = "KINEGRAPH_RUNNER_TEMPORAL_ADDRESS"
TLS = "KINEGRAPH_RUNNER_TEMPORAL_TLS"
CA = "KINEGRAPH_RUNNER_TEMPORAL_CA"
KEY = "KINEGRAPH_RUNNER_TEMPORAL_API_KEY_FILE"

# What a file named where TLS is `false` is to be.
OFF = "no file where TLS is `false`"


def told(named: Named | None = None, environ: dict[str, str] | None = None) -> Told:
    """Returns what a worker of kinds of `shop` is told, by no variable but those given."""
    return Told.read(named or Named(), {"shop"}, environ or {})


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
    file = tmp_path / "held"
    file.write_bytes(b"held")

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


@pytest.mark.parametrize(
    ("variable", "argument", "expected"),
    [
        (CA, "ca", "a file of certificates that this machine reads"),
        (KEY, "api_key_file", "a file of the API key that this machine reads"),
    ],
)
def test_a_ca_or_an_api_key_file_that_cannot_be_read_is_refused(
    tmp_path: Path, variable: str, argument: str, expected: str
) -> None:
    """A file of certificates or of the API key that cannot be read refuses the start (settings §4).

    Scenario: TLS is on, and the variable of the file names what is not there, a folder, a file by
    a path that ends in `/`, which names a folder, the null device, and a file that no one may
    read; and the code names the file that is not there.

    Expected behavior:
    - by the variable, each start is refused as `invalid_variable`, and by the code as
      `invalid_argument`, each saying what the file is to be;
    - each says why the file cannot be read, and none repeats its path.
    """
    there, shut = tmp_path / "there", tmp_path / "shut"
    there.write_bytes(b"held")
    shut.write_bytes(b"held")
    shut.chmod(0)
    paths = {
        str(tmp_path / "gone"): "No such file or directory",
        str(tmp_path): "it is a folder",
        f"{there}/": "it names a folder, not a file",
        os.devnull: "it is not a file",
        str(shut): "Permission denied",
    }

    met: list[NotStarted] = []
    for path in paths:
        with pytest.raises(NotStarted) as by_variable:
            told(environ={ADDRESS: "127.0.0.1:7233", TLS: "true", variable: path})
        met.append(by_variable.value)
    named = Named(address="127.0.0.1:7233", tls=True)
    gone = tmp_path / "gone"
    named.update(Named(ca=gone) if argument == "ca" else Named(api_key_file=gone))
    with pytest.raises(NotStarted) as by_code:
        told(named)

    assert [(each.reason, each.details) for each in met] == [
        ("invalid_variable", {"variable": variable, "expected": expected})
    ] * len(paths)
    said = f"the file that {variable} names cannot be read: "
    assert [str(each) for each in met] == [f"{said}{why}" for why in paths.values()]
    assert (by_code.value.reason, by_code.value.details) == (
        "invalid_argument",
        {"argument": argument, "expected": expected},
    )
    assert str(by_code.value) == (
        f"the file that `{argument}` names cannot be read: No such file or directory"
    )


@pytest.mark.parametrize(
    "held", [b"", b"\n", b"two words", b"\xef\xbb\xbfkey", b"key\nmore", b"\x00" * 8193]
)
def test_what_the_file_of_the_api_key_holds_refuses_no_start(tmp_path: Path, held: bytes) -> None:
    """What the file of the API key holds refuses no start: a try judges it (worker §5).

    Scenario: TLS is on, and the file of the API key holds nothing, a line ending alone, a space
    inside, a byte-order mark, a second line, or 8,193 bytes that no request's header may hold.

    Expected behavior:
    - the start is not refused, and the worker is told the file by its path.
    """
    key = tmp_path / "key"
    key.write_bytes(held)

    read = told(environ={ADDRESS: "127.0.0.1:7233", TLS: "true", KEY: str(key)})

    assert read.api_key_file == key


def test_a_relative_file_is_found_from_the_folder_that_the_program_runs_in(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """A file told by a relative path is told on by its absolute one (settings §1).

    Scenario: TLS is on, and the two files are told by their names in the folder that the program
    runs in, one by its variable and one by the code.

    Expected behavior:
    - the worker is told each by its absolute path, which holds in any folder.
    """
    ca, key = tmp_path / "ca.pem", tmp_path / "key"
    ca.write_bytes(b"held")
    key.write_bytes(b"held")
    monkeypatch.chdir(tmp_path)

    read = told(Named(address="127.0.0.1:7233", tls=True, ca=Path("ca.pem")), environ={KEY: "key"})

    assert (read.ca, read.api_key_file) == (ca, key)
