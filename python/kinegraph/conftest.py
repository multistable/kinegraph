# SPDX-License-Identifier: Apache-2.0
"""The fixtures that more than one test file takes, which pytest finds here for every test.

It stands beside `tests/` and not in it, as that folder holds as many files of code as a folder
may.
"""

from collections.abc import Iterator

import pytest
from desk import Desk, serving


@pytest.fixture
def desk() -> Iterator[Desk]:
    """A test server over plain HTTP, served on a thread of its own for the test's length."""
    yield from serving(None)
