# SPDX-License-Identifier: Apache-2.0
"""A space's name, in the one form that principals §1 admits, said once for the whole package.

A space's name is groups of lower-case letters and digits, joined by single hyphens or
underscores, 63 characters at most, as the schemas' pattern and length write it, and as the
command line refuses a space of any other form (command line §5). It stands below what reads
it, and reads nothing of kinegraph's.
"""

import re

LONGEST = 63
"""The most characters that a space's name holds (principals §1)."""

PATTERN = r"^[a-z0-9]+([-_][a-z0-9]+)*$"
"""The pattern that the schemas state for a space's name (principals §1)."""

SAID = (
    "a space's name: groups of lower-case letters and digits, joined by single hyphens or "
    "underscores, 63 characters at most"
)
"""How a space's name is written, as a refusal of one says it, in the command line's words."""


def is_a_space(text: str) -> bool:
    """Returns whether a text is written as principals §1 writes a space's name."""
    return len(text) <= LONGEST and re.fullmatch(PATTERN, text) is not None
