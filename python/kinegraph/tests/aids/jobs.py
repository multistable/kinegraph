# SPDX-License-Identifier: Apache-2.0
"""What the worker's tests serve it, and read of what it asked: its jobs, replies and calls.

The jobs are first attempts at jobs of the shop's kinds; the replies are those of the test server
in `desk.py`. A worker runs against that server until it is refused for good, at the tests' quick
pace, which the fixture `quick` of `kinegraph/conftest.py` sets.
"""

import hashlib
import socket
from collections.abc import Sequence
from datetime import UTC, datetime, timedelta
from http.server import BaseHTTPRequestHandler

import pytest
from desk import BEAT, PROBLEM, Desk, Reply, answered, called, problem, unanswered
from pydantic import JsonValue

from kinegraph import NotServed, Worker
from kinegraph.serving import Carried

# How the worker names the attempt at each job here in what it says: its run, its node and the
# SHA-256 of its tag.
NAMED = f"run `r1`, node `n1`, tag {hashlib.sha256(b't1').hexdigest()}"


# The first wait before a refused call is asked again, at the tests' quick pace.
FIRST_WAIT = 0.01

# Every wait before a refused call is asked again, at the pace of the tests of a beat that waits
# to be asked again.
PACED_WAIT = 0.5

# The refusal of a `take` that ends each test's worker: the server reads its body as a whole as
# no take, an object of another form.
ENDING = answered(
    400,
    problem(400, "invalid_input", "malformed", at="", expected="a take", found="object"),
    PROBLEM,
)


def engine_instant(at: datetime) -> str:
    """Returns an instant as the engine writes one, which is how a job's deadline is written.

    The form is `YYYY-MM-DDTHH:MM:SSZ`, in UTC, with a fraction only where there is one, of at
    most nine digits, the last of them not `0`: `isoformat()` writes six digits of microseconds,
    which can end in `0`, a form that the engine never writes.
    """
    whole = at.astimezone(UTC).strftime("%Y-%m-%dT%H:%M:%S")
    fraction = f"{at.microsecond:06d}".rstrip("0")
    return f"{whole}.{fraction}Z" if fraction else f"{whole}Z"


def instant(seconds: float) -> str:
    """Returns the instant that is the seconds given away, as a job's deadline is written."""
    return engine_instant(datetime.now(UTC) + timedelta(seconds=seconds))


def job(
    key: str,
    kind: str = "shop.order@1",
    deadline: str | None = None,
    config: dict[str, JsonValue] | None = None,
    reads: Sequence[tuple[str, str]] = (),
) -> dict[str, JsonValue]:
    """Returns the first attempt at a job of a kind.

    Its deadline is the one given, or half a minute away; its configuration is the one given, or
    an order's; and each read given is a secret's name and the position that it fills.
    """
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
        "given": {"config": {"order_id": "o1"} if config is None else config},
        "secrets": [{"name": name, "at": at} for name, at in reads],
        "deadline": deadline or instant(30),
        "trace": f"00-{'1' * 32}-{'2' * 16}-01",
    }


def jobs(*handed: JsonValue) -> Reply:
    """Returns the reply to a `take` that hands out the jobs given."""
    return answered(200, {"jobs": list(handed)})


def by_call(**replies: list[Reply]) -> list[Reply]:
    """Returns the test server's replies that answer each call with the next reply given for it.

    A call that has no reply left is given none, as the test server gives none where it has none.
    """

    def reply(clerk: BaseHTTPRequestHandler) -> None:
        # Taken in one step, as the test server takes its reply: two calls of one name are
        # answered on threads of their own, and could both find the last.
        try:
            chosen = replies.get(called(clerk.path), []).pop(0)
        except IndexError:
            chosen = unanswered
        chosen(clerk)

    return [reply] * sum(len(given) for given in replies.values())


def calls(desk: Desk) -> list[tuple[str, JsonValue]]:
    """Returns each call that the test server was asked, by its name and its body."""
    return [(asked.name, asked.body) for asked in desk.asked]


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


def beat() -> tuple[str, JsonValue]:
    """Returns a `beat` as a worker asks it for the attempt at the job `k1`, which `BEAT` holds."""
    return ("beat", BEAT.model_dump(mode="json"))


def served(desk: Desk, *carried: Carried, max_jobs: int = 1) -> NotServed:
    """Runs a worker of the kinds given against the test server until it is refused for good.

    It returns why the worker ended.
    """
    with pytest.raises(NotServed) as ended:
        Worker(carried, server=desk.address, space="shop", max_jobs=max_jobs).run()
    return ended.value
