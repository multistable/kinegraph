# SPDX-License-Identifier: Apache-2.0
"""A planted fault, after a case that is none: its guard holds it to what it asks."""

from typing import Literal


def shown(state: Literal["asked", "refused"], count: int) -> bool:
    """Returns whether what was said is shown."""
    match state:
        case "asked":
            return True
        case _ if count:
            return True
        # The fault: a new case would go there unseen.
        case _:
            return False
