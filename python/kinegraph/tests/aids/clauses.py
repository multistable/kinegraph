# SPDX-License-Identifier: Apache-2.0
"""What the clauses of a client of the runs read: the run that they read, and the client that asks.

The clauses stand in more than one file, as `tests/client/test_runs.py` and those beside it, and
each reads the run, a record of it and the client made here.
"""

import asyncio
from collections.abc import Callable, Coroutine
from typing import TypeVar

import pytest
from desk import Desk
from pydantic import JsonValue

from kinegraph.client import Refusal, Runs
from kinegraph.server import Server

T = TypeVar("T")

# The id of the run that each clause starts or reads.
RUN = "r1"

# A run's own fields as a server writes them, `running`, which each clause gives the status that it
# reads.
RUNNING: dict[str, JsonValue] = {
    "run": RUN,
    "workflow": "refunds",
    "revision": "sha256:" + "0" * 64,
    "edition": 1,
    "status": "running",
    "written_by": "machine",
    "trigger": "on_start",
    "input": {},
    "started_at": "2026-12-25T09:00:00Z",
    "open": [],
    "changed": 1,
}


def record(number: int, **run: JsonValue) -> dict[str, JsonValue]:
    """Returns a reply to `read` numbered as given, whose run holds the members given over its own.

    The run's own fields are `RUNNING`'s under those given, and are left out where `run` is `None`.
    """
    held: dict[str, JsonValue] = {
        "number": number,
        "firings": [],
        "tokens": [],
        "messages": [],
        "receipts": [],
        "asked_jobs": [],
        "asked_approvals": [],
        "turn_summaries": [],
    }
    if run.get("run", RUN) is not None:
        held["run"] = {**RUNNING, **run}
    return held


def made(desk: Desk) -> Runs:
    """Returns the client of the space `shop` at the test server, with no credential."""
    return Runs(Server.told(desk.address, "shop", {}, "client"))


def ran(act: Callable[[], Coroutine[object, object, T]]) -> T:
    """Returns what an act of the client gives, run to its end."""
    return asyncio.run(act())


def refused(act: Callable[[], Coroutine[object, object, object]]) -> Refusal:
    """Returns the refusal that an act of the client raises, and fails where it raises none."""
    with pytest.raises(Refusal) as raised:
        ran(act)
    return raised.value
