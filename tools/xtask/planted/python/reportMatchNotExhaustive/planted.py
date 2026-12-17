# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""

from typing import Literal


def shown(state: Literal["asked", "refused"]) -> None:
    """Shows what was said."""
    # The fault: a case has no line.
    match state:
        case "asked":
            pass
