# SPDX-License-Identifier: Apache-2.0
"""The fixtures that more than one test file takes, which pytest finds here for every test.

It stands beside `tests/` and not in it, as that folder holds as many files of code as a folder
may.
"""

from collections.abc import Iterator

import pytest
from desk import Desk, serving
from jobs import FIRST_WAIT

from kinegraph import server
from kinegraph import serving as loop


@pytest.fixture
def desk() -> Iterator[Desk]:
    """A test server over plain HTTP, served on a thread of its own for the test's length."""
    yield from serving(None)


@pytest.fixture
def quick(monkeypatch: pytest.MonkeyPatch) -> None:
    """Makes a worker's beats short, and the waits after a refusal of a worker and of a client.

    A worker beats every twentieth of a second, a worker and a client wait from `FIRST_WAIT` to a
    fiftieth of a second before they ask a refused call again, and a worker starts with no
    argument.
    """
    monkeypatch.setattr(loop, "_BEAT_SECONDS", 0.05)
    monkeypatch.setattr(server, "_FIRST_WAIT", FIRST_WAIT)
    monkeypatch.setattr(server, "_LAST_WAIT", 0.02)
    monkeypatch.setattr("sys.argv", ["worker"])
