# SPDX-License-Identifier: Apache-2.0
"""A credential, read from its variable or its file, and judged as the command line judges one.

What is read is no credential where the file cannot be read, or what is left once the white space
around it is left out is empty, not UTF-8, longer than 8 KiB, or holds white space inside or a
control character (command line §5, principals §2). It imports nothing of kinegraph's.
"""

import unicodedata
from pathlib import Path
from typing import Literal

# The longest credential that a server reads, in bytes (principals §2).
_CREDENTIAL_BYTES = 8 * 1024


Unusable = Literal["unreadable", "empty", "too_long", "white_space", "control_character"]
"""Why what was read is no credential, as the word of `credential_unusable`'s `why` (command line
§5): the file cannot be read or what is read is not UTF-8, or by what the credential holds."""


class UnusableError(Exception):
    """What was read is no credential (command line §5).

    `why` says why by the word that `credential_unusable`'s `why` says, and the message says it by
    a sentence that follows the name of what was read.
    """

    def __init__(self, said: str, *, why: Unusable) -> None:
        """Makes the refusal of what was read, with its sentence and its word."""
        super().__init__(said)
        self.why: Unusable = why


def credential_of(source: str | Path) -> str:
    """Returns the credential that a variable or a file holds, or refuses what is none.

    The white space around it is left out. What is left is no credential where it is empty, not
    UTF-8, longer than 8 KiB, or holds white space inside or a control character (command line §5).
    A file's bytes are read as a variable's are, where those that are not UTF-8 are held as lone
    surrogates, so that each is judged once, and no error that holds what was read is raised.
    """
    if isinstance(source, Path):
        try:
            text = source.read_bytes().decode(errors="surrogateescape")
        except OSError as error:
            said = f"cannot be read: {error.strerror or error}"
            raise UnusableError(said, why="unreadable") from error
    else:
        text = source
    credential = text.strip()
    if not credential:
        said = "holds no credential: it is empty"
        raise UnusableError(said, why="empty")
    written = utf8(credential)
    if written is None:
        said = "holds text that is not UTF-8"
        raise UnusableError(said, why="unreadable")
    if len(written) > _CREDENTIAL_BYTES:
        said = "holds no credential: it is longer than 8 KiB"
        raise UnusableError(said, why="too_long")
    if any(character.isspace() for character in credential):
        said = "holds no credential: it holds white space inside"
        raise UnusableError(said, why="white_space")
    if any(unicodedata.category(character) == "Cc" for character in credential):
        said = "holds no credential: it holds a control character"
        raise UnusableError(said, why="control_character")
    return credential


def utf8(text: str) -> bytes | None:
    """Returns the text as UTF-8, or None where it holds a lone surrogate, which UTF-8 cannot write.

    Python holds each byte of a variable that is not UTF-8 as one, and the encoding's error would
    hold the text.
    """
    try:
        return text.encode()
    except UnicodeEncodeError:
        return None
