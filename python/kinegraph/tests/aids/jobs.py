# SPDX-License-Identifier: Apache-2.0
"""What the worker's tests serve it, and read of what it asked: its jobs, replies and calls.

The jobs are first attempts at jobs of the shop's kinds; the replies are those of the test server
in `desk.py`.
"""

import hashlib
import socket
import time
from datetime import UTC, datetime, timedelta
from http.server import BaseHTTPRequestHandler

from desk import BEAT as BEATEN
from desk import Desk, Reply, answered
from pydantic import JsonValue

# What every refusal of the test server sends beside its problem.
PROBLEM = ("Content-Type", "application/problem+json")

# When the test server was asked each call that `by_call` answers, in order.
ASKED_AT: list[float] = []

# How the worker names the attempt at each job here in what it says: its run, its node and the
# SHA-256 of its tag.
NAMED = f"run `r1`, node `n1`, tag {hashlib.sha256(b't1').hexdigest()}"


def problem(status: int, code: str, reason: str) -> JsonValue:
    """Returns a server's problem of a class and a reason."""
    return {
        "type": f"/v1/reasons/{reason}",
        "status": status,
        "title": f"The {reason} title.",
        "code": code,
        "reason": reason,
        "details": {},
        "fix": f"The {reason} fix.",
    }


# The refusal of a `take` that ends each test's worker.
ENDING = answered(400, problem(400, "invalid_input", "malformed"), PROBLEM)


def instant(seconds: float) -> str:
    """Returns the instant that is the seconds given away, as a job's deadline is written."""
    return (datetime.now(UTC) + timedelta(seconds=seconds)).isoformat().replace("+00:00", "Z")


def job(key: str, kind: str = "shop.order@1", deadline: str | None = None) -> JsonValue:
    """Returns the first attempt at a job of a kind, whose deadline is half a minute away."""
    name, version = kind.split("@")
    return {
        "key": key,
        "attempt": 1,
        "kind": name,
        "version": version,
        "run": "r1",
        "node": "n1",
        "tag": "t1",
        "space": "shop",
        "given": {"config": {"order_id": "o1"}},
        "secrets": [],
        "deadline": deadline or instant(30),
        "trace": f"00-{'1' * 32}-{'2' * 16}-01",
    }


def jobs(*handed: JsonValue) -> Reply:
    """Returns the reply to a `take` that hands out the jobs given."""
    return answered(200, {"jobs": list(handed)})


def by_call(**replies: list[Reply]) -> list[Reply]:
    """Returns the test server's replies that answer each call with the next reply given for it."""

    def reply(handler: BaseHTTPRequestHandler) -> None:
        ASKED_AT.append(time.monotonic())
        replies[handler.path.rsplit("/", 1)[1]].pop(0)(handler)

    return [reply] * sum(len(given) for given in replies.values())


def calls(desk: Desk) -> list[tuple[str, JsonValue]]:
    """Returns each call that the test server was asked, by its name and its body."""
    return [(asked.path.rsplit("/", 1)[1], asked.body) for asked in desk.asked]


def take(max_jobs: int = 1, wait_seconds: int = 60, *kinds: str) -> tuple[str, JsonValue]:
    """Returns a `take` as a worker that carries the kinds given, or `shop.order@1`, asks it."""
    body: JsonValue = {
        "protocol": 1,
        "name": socket.gethostname(),
        "build": "",
        "kinds": list(kinds or ["shop.order@1"]),
        "max_jobs": max_jobs,
        "wait_seconds": wait_seconds,
    }
    return ("take", body)


BEAT = ("beat", BEATEN.model_dump(mode="json"))
