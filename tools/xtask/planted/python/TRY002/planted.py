# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""


def refuse() -> None:
    """Refuses."""
    why = "it is not known"
    # The fault: the failure has no type of its own.
    raise Exception(why)
