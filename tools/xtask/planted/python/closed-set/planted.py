# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""

from typing import Literal


def shown(state: Literal["asked", "refused"]) -> bool:
    """Returns whether what was said is shown."""
    match state:
        case "asked":
            return True
        # The fault: a new case would go there unseen.
        case _:
            return False
