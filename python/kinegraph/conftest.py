# SPDX-License-Identifier: Apache-2.0
"""The fixtures that more than one test file takes, which pytest finds here for every test.

It stands beside `tests/` and not in it, as that folder holds as many files of code as a folder
may.
"""

from collections.abc import Iterator

import pytest
from desk import Desk, serving
from jobs import FIRST_WAIT

from kinegraph import serving as loop
from kinegraph.server import asking


@pytest.fixture
def desk() -> Iterator[Desk]:
    """A test server over plain HTTP, served on a thread of its own for the test's length."""
    yield from serving(None)


@pytest.fixture
def quick(monkeypatch: pytest.MonkeyPatch) -> None:
    """Makes a worker's beats and its waits after a refusal short, and starts it with no argument.

    A worker beats every twentieth of a second, and waits from `FIRST_WAIT` to a fiftieth of a
    second before it asks a refused call again.
    """
    monkeypatch.setattr(loop, "_BEAT_SECONDS", 0.05)
    monkeypatch.setattr(asking, "_FIRST_WAIT", FIRST_WAIT)
    monkeypatch.setattr(asking, "_LAST_WAIT", 0.02)
    monkeypatch.setattr("sys.argv", ["worker"])
