# SPDX-License-Identifier: Apache-2.0
"""The tests of a credential as `credential_of` reads it from its variable or its file.

How `Server.told` refuses a start for what it reads is in `test_server_told.py`.
"""

from pathlib import Path

import pytest

from kinegraph.server.credential import UnusableError, credential_of


@pytest.mark.parametrize(
    ("held", "said", "why"),
    [
        pytest.param(b" \n", "holds no credential: it is empty", "empty", id="empty"),
        pytest.param(b"s3cr3t\xff", "holds text that is not UTF-8", "unreadable", id="not-utf-8"),
        pytest.param(
            b"s3cr3t" * 1365 + b"s3c",
            "holds no credential: it is longer than 8 KiB",
            "too_long",
            id="long",
        ),
        pytest.param(
            b"s3cr3t s3cr3t",
            "holds no credential: it holds white space inside",
            "white_space",
            id="white-space",
        ),
        pytest.param(
            b"s3cr3t\x7f",
            "holds no credential: it holds a control character",
            "control_character",
            id="control",
        ),
    ],
)
def test_what_is_no_credential_is_refused_with_why_and_nothing_of_it(
    tmp_path: Path, held: bytes, said: str, why: str
) -> None:
    """What is no credential is refused, saying why, as its variable or its file holds it.

    Scenario: each is given as a variable's text, where Python holds a byte that is not UTF-8 as
    a lone surrogate, and in a file: an empty one, one with a byte that is not UTF-8, one of
    8,193 bytes, one with white space inside, and one with a control character.

    Expected behavior:
    - each is refused as `UnusableError`, whose message says why, and holds nothing of what was
      read, and whose `why` says it by `credential_unusable`'s word: `unreadable` for what is
      not UTF-8.
    """
    file = tmp_path / "credential"
    file.write_bytes(held)

    with pytest.raises(UnusableError) as given:
        credential_of(held.decode(errors="surrogateescape"))
    with pytest.raises(UnusableError) as named:
        credential_of(file)

    assert (str(given.value), str(named.value)) == (said, said)
    assert (given.value.why, named.value.why) == (why, why)


def test_the_white_space_around_a_credential_is_left_out() -> None:
    """The white space around a credential is left out, the four separators among it.

    Scenario: a credential with a space, U+001C and U+001D before it, and a line feed, U+001E
    and U+001F after it, is read.

    Expected behavior:
    - the credential alone is read.
    """
    assert credential_of("\x1c\x1d s3cr3t\n\x1e\x1f") == "s3cr3t"


def test_a_file_that_cannot_be_read_holds_no_credential(tmp_path: Path) -> None:
    """A file that cannot be read holds no credential.

    Scenario: the file that is to hold the credential is not there.

    Expected behavior:
    - it is refused as `UnusableError`, whose message says that it cannot be read, and why, and
      whose `why` is `unreadable`.
    """
    with pytest.raises(UnusableError) as named:
        credential_of(tmp_path / "credential")

    assert str(named.value).startswith("cannot be read: ")
    assert named.value.why == "unreadable"
