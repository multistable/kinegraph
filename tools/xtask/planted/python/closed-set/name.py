# SPDX-License-Identifier: Apache-2.0
"""A planted fault, after a `match` that holds none: its last case refuses whatever has no line."""

from typing import Literal, assert_never


def shown(state: Literal["asked", "refused"]) -> str:
    """Returns what is shown of what was said."""
    match state:
        case "asked" | "refused":
            pass
        case _:
            assert_never(state)
    match state:
        case "asked":
            return "a question"
        # The fault: the name takes the other cases, as `_` does.
        case other:
            return other
