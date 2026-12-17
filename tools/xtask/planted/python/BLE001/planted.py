# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""


def asked(answer: str) -> int:
    """Returns the number asked for."""
    try:
        return int(answer)
    # The fault: it takes every failure for the one that it knows.
    except Exception:
        return 0
