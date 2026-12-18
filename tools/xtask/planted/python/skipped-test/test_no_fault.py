# SPDX-License-Identifier: Apache-2.0
"""No fault: marks and calls of pytest that skip nothing."""

import pytest


@pytest.mark.parametrize("text", ["1"])
def test_a_text_is_read(text: str) -> None:
    """A text is read as its number.

    Scenario: the text is read.

    Expected behavior:
    - it is one, and a word is refused.
    """
    with pytest.raises(ValueError, match="invalid"):
        int("one")
    if int(text) != 1:
        pytest.fail("not one")
