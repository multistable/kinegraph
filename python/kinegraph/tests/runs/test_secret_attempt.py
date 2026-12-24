# SPDX-License-Identifier: Apache-2.0
"""One attempt at a job whose configuration reads secrets, and what leaves it, or stays after it.

What `kinegraph.runs.secret` does alone is in `test_secret.py` and
`test_secret_withheld_cases.py`, and what leaves a whole worker, over generated values, is law
17's suite.
"""

import asyncio
import json
from collections.abc import Callable
from pathlib import Path
from typing import Annotated

import pytest
from pydantic import BaseModel, ConfigDict, Field, JsonValue
from shop import Busy, Keyed, Slip, handed, same, settled

from kinegraph import Example, Job, Takes, effect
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
    - the attempt fails with `given.violated`, at the key under `/config`, and the call is not
      made.
    """
    body = settled(keyed(tmp_path, "short")())

    failure = body["failure"]
    assert isinstance(failure, dict)
    assert (failure["type"], failure["details"]) == (
        "given.violated",
        {
            "at": "/config/key",
            "expected": "String should have at least 8 characters",
            "found": "string",
        },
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


def test_the_reading_of_a_configuration_keeps_no_value_after_its_attempt(tmp_path: Path) -> None:
    """The model's reading of the configuration with its secrets in keeps none of its texts.

    Scenario: the call keeps the key that it was given; once the attempt is over, the model of the
    configuration reads a text equal to the one that the attempt read.

    Expected behavior:
    - the key that the model reads then is another object than the one that the call kept: no
      cache of the JSON reader held the value past the attempt.
    """
    attempt = keyed(tmp_path, "an-invented-key")
    attempt()
    (kept,) = KEYS

    again = Keyed.model_validate_json(json.dumps({"order_id": "o1", "key": "an-invented-key"}))

    assert again.key == kept
    assert again.key is not kept


def test_a_job_not_in_form_that_the_code_raises_crashes_the_attempt(tmp_path: Path) -> None:
    """Only the library's own judging of a job raises `NotInForm` out of an attempt.

    Scenario: the call raises `NotInForm` itself.

    Expected behavior:
    - the attempt fails with `attempt.crashed`, as for any other error of the code.
    """
    attempt = keyed(tmp_path, "an-invented-key")
    FAILED[:] = [NotInForm("raised by the code")]

    failure = settled(attempt())["failure"]

    assert isinstance(failure, dict)
    assert (failure["type"], failure["retryable"]) == ("attempt.crashed", True)


def test_a_value_that_an_error_writes_escaped_leaves_as_it_was_written(tmp_path: Path) -> None:
    """A value that an error's own text holds escaped is not found: the limit that worker §2 states.

    Withholding finds a value as it was given; it does not find one that the code, or what it
    calls, wrote otherwise. A `KeyError` writes its key as Python writes the text of a string,
    each line feed as an escape.

    Scenario: the key is three lines, which its file keeps whole, and the call raises a `KeyError`
    of it.

    Expected behavior:
    - the attempt fails with `attempt.crashed`, and its message holds the key as the `KeyError`
      wrote it, escaped, not withheld.
    """
    value = "an\ninvented\nkey\n"
    attempt = keyed(tmp_path, value)
    FAILED[:] = [KeyError(value)]

    failure = settled(attempt())["failure"]

    assert isinstance(failure, dict)
    assert failure["message"] == f"KeyError: {value!r}"


class Capped(BaseModel):
    """What a capped call takes: a key of eight characters at most."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    key: Annotated[str, Takes.secret, Field(max_length=8)]
    """The key."""


@effect("shop.cap@1", examples=[Example(Capped(key="k"), Slip(slip_id="k"))])
async def cap(_job: Job, config: Capped) -> Slip:
    """Call the desk with a short key."""
    return Slip(slip_id=config.key)


def test_a_value_that_its_model_refuses_leaves_no_part_of_it_in_the_violation(
    tmp_path: Path,
) -> None:
    """A configuration refused for its secret says the model's bound, and no part of the value.

    Scenario: the key is 64 characters, past the model's bound of eight, longer than the model
    library writes an input whole in its own error.

    Expected behavior:
    - the attempt fails with `given.violated`, at the key;
    - no text of the failure holds four characters of the key in a row.
    """
    value = "Zq7Xw9Kp" * 8
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "desk_key").write_text(value)
    job = handed({"key": None}, ("desk_key", "/key"))

    failure = settled(asyncio.run(cap.attempt(job, secrets=tmp_path)))["failure"]

    assert isinstance(failure, dict)
    assert failure["type"] == "given.violated"
    details = failure["details"]
    assert isinstance(details, dict)
    assert details["at"] == "/config/key"
    written = json.dumps(failure)
    assert [
        value[at : at + 4] for at in range(len(value) - 3) if value[at : at + 4] in written
    ] == []
