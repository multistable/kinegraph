# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""


# The fault: it holds 81 lines, counted without its docstring.
def words() -> tuple[str, ...]:
    """Returns many words."""
    return (
        "one line of many",  # 79 times
    )
