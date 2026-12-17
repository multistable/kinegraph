# SPDX-License-Identifier: Apache-2.0
"""A planted fault, after a function that is none: it holds 80 lines, and may hold as many."""


def _most() -> tuple[str, ...]:
    return (
        "one line of many",  # 78 times
    )


# The fault: it holds 81 lines, and no docstring.
def _more() -> tuple[str, ...]:
    return (
        "one line of many",  # 79 times
    )


WORDS = _most() + _more()
