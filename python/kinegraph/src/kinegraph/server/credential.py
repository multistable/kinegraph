# SPDX-License-Identifier: Apache-2.0
"""A credential, read from its variable or its file, and judged as the command line judges one.

What is read is no credential where the file cannot be read, or what is left once the white space
around it is left out is empty, not UTF-8, longer than 8 KiB, or holds white space inside or a
control character (command line §5, principals §2). It imports nothing of kinegraph's.
"""

import unicodedata
from pathlib import Path

# The longest credential that a server reads, in bytes (principals §2).
_CREDENTIAL_BYTES = 8 * 1024


class UnusableError(Exception):
    """What was read is no credential, for the reason that the message says (command line §5)."""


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
            why = f"cannot be read: {error.strerror or error}"
            raise UnusableError(why) from error
    else:
        text = source
    credential = text.strip()
    if not credential:
        why = "holds no credential: it is empty"
        raise UnusableError(why)
    written = utf8(credential)
    if written is None:
        why = "holds text that is not UTF-8"
        raise UnusableError(why)
    if len(written) > _CREDENTIAL_BYTES:
        why = "holds no credential: it is longer than 8 KiB"
        raise UnusableError(why)
    if any(character.isspace() for character in credential):
        why = "holds no credential: it holds white space inside"
        raise UnusableError(why)
    if any(unicodedata.category(character) == "Cc" for character in credential):
        why = "holds no credential: it holds a control character"
        raise UnusableError(why)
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
