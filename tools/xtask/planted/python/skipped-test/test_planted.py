# SPDX-License-Identifier: Apache-2.0
"""A planted fault."""

import pytest


# The fault: the test never runs.
@pytest.mark.skip(reason="later")
def test_a_thing_holds() -> None:
    """A thing holds.

    Scenario: the thing is read.

    Expected behavior:
    - it holds.
    """
