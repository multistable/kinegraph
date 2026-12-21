# SPDX-License-Identifier: Apache-2.0
"""One attempt at a job whose configuration reads secrets, and what leaves it, or stays after it.

What `kinegraph.runs.secret` does alone is in `test_secret.py`, and what leaves a whole worker,
over generated values, is law 17's suite.
"""

import asyncio
from collections.abc import Callable
from pathlib import Path

import pytest
from pydantic import JsonValue
from shop import Busy, Keyed, Slip, handed, same, settled

from kinegraph import Example, Job, effect
from kinegraph.runs.secret import NotInForm

# The keys that the call to the desk was given, and the error that it raises, which a test sets.
KEYS: list[str] = []
FAILED: list[Exception] = []


@effect(
    "shop.call@1",
    examples=[Example(Keyed(order_id="o1", key="an-invented-key"), Slip(slip_id="o1"))],
    failures=[Busy],
)
async def call(_job: Job, config: Keyed) -> Slip:
    """Call the desk with its key, and give back what it says."""
    KEYS.append(config.key)
    if FAILED:
        raise FAILED[0]
    return Slip(slip_id=f"{config.order_id} with {config.key}")


def keyed(
    tmp_path: Path, value: str | None, at: str = "/key"
) -> Callable[[], dict[str, JsonValue]]:
    """Returns an attempt at a call whose key is the secret `desk_key`, which holds the value."""
    KEYS.clear()
    FAILED.clear()
    (tmp_path / "shop").mkdir()
    if value is not None:
        (tmp_path / "shop" / "desk_key").write_text(value)
    job = handed({"order_id": "o1", "key": None}, ("desk_key", at))
    return lambda: asyncio.run(call.attempt(job, secrets=tmp_path))


@pytest.mark.parametrize(
    ("failed", "left"),
    [
        pytest.param(None, {"result": {"slip_id": "o1 with [withheld]"}}, id="result"),
        pytest.param(
            LookupError("refused an-invented-key"),
            {"failure": {"type": "attempt.crashed", "message": "LookupError: refused [withheld]"}},
            id="crash",
        ),
    ],
)
def test_a_secret_is_put_in_and_withheld_from_what_the_attempt_settles(
    tmp_path: Path, failed: Exception | None, left: dict[str, JsonValue]
) -> None:
    """A secret's value is read from its file, given to the code, and withheld from the body.

    Scenario: the desk's key is a file of the folder of secrets, ended by a line feed; the call
    gives back a slip that holds it, or raises an error whose text holds it.

    Expected behavior:
    - the code is given the key, without its line ending;
    - the body holds `[withheld]` where the key stood, and passes its definition.
    """
    attempt = keyed(tmp_path, "an-invented-key\n")
    FAILED[:] = [] if failed is None else [failed]

    body = settled(attempt())

    assert KEYS == ["an-invented-key"]
    for part, expected in left.items():
        held = body[part]
        assert isinstance(held, dict)
        assert isinstance(expected, dict)
        assert {name: held[name] for name in expected} == expected


def test_a_failure_whose_type_holds_a_secret_leaves_withheld_and_unjudged(tmp_path: Path) -> None:
    """Withholding is the last thing done to a body, which is not judged again.

    Scenario: the desk's key is `shop.busy`, and the call fails with `shop.busy`.

    Expected behavior:
    - the failure's type is `[withheld]`, which its definition refuses, and the body is given back
      as it is.
    """
    attempt = keyed(tmp_path, "shop.busy")
    FAILED[:] = [Busy("busy", retryable=True)]

    body = attempt()

    assert body["failure"] == {"type": "[withheld]", "message": "busy", "retryable": True}


def test_a_secret_with_no_value_fails_the_attempt_and_runs_no_code(tmp_path: Path) -> None:
    """A secret whose file is missing fails the attempt with `secret.not_found`, before any code.

    Scenario: the folder of the space holds no file of the desk's key.

    Expected behavior:
    - the attempt fails with `secret.not_found`, which another attempt may not mend, naming the
      secret and what was not found, and its body passes its definition;
    - the call is not made.
    """
    body = settled(keyed(tmp_path, None)())

    message = (
        "No value of the secret `desk_key` is found: the space's folder holds no file of its "
        "name to read."
    )
    failure = {
        "type": "secret.not_found",
        "message": message,
        "details": {"name": "desk_key", "what": "file"},
        "retryable": False,
    }
    assert same(body, {"protocol": 1, "key": "k1", "attempt": 2, "failure": failure})
    assert KEYS == []


def test_a_configuration_refused_with_its_secret_in_fails_as_violated(tmp_path: Path) -> None:
    """The configuration is judged by its model once its secrets are in.

    Scenario: the desk's key is five characters, and the model asks for eight.

    Expected behavior:
    - the attempt fails with `config.violated`, at the key, and the call is not made.
    """
    body = settled(keyed(tmp_path, "short")())

    failure = body["failure"]
    assert isinstance(failure, dict)
    assert (failure["type"], failure["details"]) == (
        "config.violated",
        {"at": "/key", "expected": "String should have at least 8 characters", "found": "string"},
    )
    assert KEYS == []


def test_a_read_at_no_null_position_is_not_a_job_and_runs_no_code(tmp_path: Path) -> None:
    """A job whose read names no position that holds null is refused, and gives no body.

    Scenario: the read names `/order_id`, which holds the order.

    Expected behavior:
    - the attempt raises `NotInForm`, and the call is not made.
    """
    attempt = keyed(tmp_path, "an-invented-key", "/order_id")

    with pytest.raises(NotInForm):
        attempt()

    assert KEYS == []
