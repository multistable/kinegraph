# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""


def fail(*, why: str) -> None:
    """Fails."""
    # The fault: a caller can tell it from no other.
    raise ValueError(why)
