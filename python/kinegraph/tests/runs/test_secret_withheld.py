# SPDX-License-Identifier: Apache-2.0
"""Law 17's suite of the worker's library: no secret's value leaves a worker (foundations L17).

Withholding finds a value as it was given, of four characters or more (worker §2). The suite
gives a kind's code values of every sort, and the code puts each into what it gives back: a text,
an item of a list and a key of its result, the text of an error that it did not state, and the
message and the details of a failure that it states. What leaves is judged as a structure, each
text and each key of it, as JSON writes some characters with an escape. A value that the
library's own words or the test's hold already, as where a value is `held]`, says nothing of
withholding, and is not judged.
"""

import asyncio
import json
import logging
from pathlib import Path
from typing import Annotated, Literal

import pytest
from desk import Desk, answered
from hypothesis import HealthCheck, assume, given, settings
from hypothesis import strategies as st
from jobs import ENDING, by_call, calls, job, jobs
from pydantic import BaseModel, ConfigDict, JsonValue
from shop import handed

from kinegraph import Example, Job, NotServed, StatedFailure, Takes, Worker, effect

# A value that no test gives, which stands in for one to find what leaves without any.
STAND_IN = "\U000e0041\U000e0042\U000e0043\U000e0044"


class Leaky(BaseModel):
    """What a leaky call takes: what it does with its key, and the key."""

    model_config = ConfigDict(extra="forbid", use_attribute_docstrings=True)

    mode: Literal["result", "crash", "stated"]
    """Where the call puts its key: in its result, in an error, or in a failure that it states."""
    key: Annotated[str, Takes.secret]
    """The key."""


class Said(BaseModel):
    """What a leaky call gives: its key in a text, in a list, and as a key of an object."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    said: str
    """A text that holds the key."""
    lines: list[str]
    """Texts, the second of which is the key."""
    by: dict[str, str]
    """An object whose one key is the key."""


class Told(BaseModel):
    """What a leaky failure holds."""

    model_config = ConfigDict(use_attribute_docstrings=True)

    told: str
    """The key."""


class Leaked(StatedFailure):
    """The call failed, and says its key."""

    error_type = "shop.leaked"
    Details = Told


@effect(
    "shop.leak@1",
    examples=[Example(Leaky(mode="result", key="k"), Said(said="k", lines=[], by={}))],
    failures=[Leaked],
)
async def leak(_job: Job, config: Leaky) -> Said:
    """Put the key where the mode says."""
    match config.mode:
        case "result":
            return Said(
                said=f"the key {config.key}.", lines=["k", config.key], by={config.key: "k"}
            )
        case "crash":
            refused = f"refused {config.key}"
            raise LookupError(refused)
        case "stated":
            leaked = f"leaked {config.key}"
            raise Leaked(leaked, retryable=False, details=Told(told=config.key))


def texts(value: JsonValue) -> list[str]:
    """Returns each text of a JSON value, each key of an object among them."""
    if isinstance(value, str):
        return [value]
    if isinstance(value, list):
        return [text for item in value for text in texts(item)]
    if isinstance(value, dict):
        return [text for key, item in value.items() for text in [key, *texts(item)]]
    return []


def kept(value: str) -> bool:
    """Returns whether a value is one that its file gives as it is: not one line with its end."""
    return not (value.count("\n") == 1 and value.endswith("\n"))


# Values of every sort: any text, texts too short to be withheld, texts of the characters that
# JSON escapes or that are outside ASCII, and texts that are themselves the text of a JSON string.
VALUES = st.one_of(
    st.text(min_size=4, max_size=24),
    st.text(min_size=1, max_size=3),
    st.text('"\\\n\r\t\x00\x1f\x7f\u00e9\u2028\U0001f511 ', min_size=4, max_size=12),
    st.text(min_size=2, max_size=12).map(json.dumps),
).filter(kept)


def attempted(folder: Path, mode: str, value: str) -> dict[str, JsonValue]:
    """Returns what an attempt in the mode given settles with, its key's file holding the value."""
    (folder / "shop").mkdir(exist_ok=True)
    (folder / "shop" / "shop_key").write_text(value, encoding="utf-8", newline="")
    reading = handed({"mode": mode, "key": None}, ("shop_key", "/key"))
    reading = reading.model_copy(update={"kind": "shop.leak"})
    return asyncio.run(leak.attempt(reading, secrets=folder))


@settings(
    database=None,
    deadline=None,
    max_examples=60,
    suppress_health_check=[HealthCheck.function_scoped_fixture],
)
@given(value=VALUES, mode=st.sampled_from(["result", "crash", "stated"]))
def test_no_value_of_four_characters_or_more_leaves_an_attempt(
    tmp_path: Path, value: str, mode: str
) -> None:
    """What an attempt settles with holds no value of a secret that it was given.

    Scenario: a kind's code is given a key of every sort, and puts it in its result, in an error
    that it raises, or in a failure that it states.

    Expected behavior:
    - no text and no key of the body holds the key, where it is four characters or more;
    - where it is shorter, it is left as it was.
    """
    held = texts(attempted(tmp_path, mode, STAND_IN))
    assume(not any(value in text for text in held))

    body = attempted(tmp_path, mode, value)

    found = [text for text in texts(body) if value in text]
    if len(value) >= len("four"):
        assert found == []
    else:
        assert found != []


# A value of each sort that the worker is given, each plainly invented.
SORTS = [
    pytest.param('an "invented" key', id="quote"),
    pytest.param("C:\\invented\\key", id="backslash"),
    pytest.param("invented\x00\x1fkey", id="control"),
    pytest.param("clé-inventée-\U0001f511", id="outside-ascii"),
    pytest.param(json.dumps("invented key"), id="a-json-string"),
    pytest.param("an\ninvented\nkey\n", id="lines"),
]


@pytest.mark.parametrize("value", SORTS)
def test_no_value_leaves_the_worker_in_a_body_a_line_or_an_error(
    desk: Desk,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    caplog: pytest.LogCaptureFixture,
    value: str,
) -> None:
    """Nothing that leaves a worker holds a secret's value, nor a path under its folder.

    Scenario: a worker is handed three jobs whose code puts the key in its result, in an error and
    in a stated failure, and a fourth that reads a secret with no file; every settlement is
    answered `accepted`, and the next `take` is refused for good. The key is of each sort.

    Expected behavior:
    - no body of `settle`, as the test server read it, holds the key in a text or a key, nor the
      folder's path;
    - no line that any logger was given, and not the text of the error that `run()` ends with,
      holds either.
    """
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "shop_key").write_text(value, encoding="utf-8", newline="")
    monkeypatch.setenv("KINEGRAPH_SECRETS", str(tmp_path))
    monkeypatch.setattr("sys.argv", ["worker"])
    handing = [
        job(f"k-{mode}", "shop.leak@1", config={"mode": mode, "key": None}, reads=[(name, "/key")])
        for mode, name in [
            ("result", "shop_key"),
            ("crash", "shop_key"),
            ("stated", "shop_key"),
            ("result", "none_key"),
        ]
    ]
    accepted = answered(200, {"verdict": "accepted"})
    desk.replies += by_call(take=[jobs(*handing), ENDING], settle=[accepted] * len(handing))
    caplog.set_level(logging.DEBUG)

    with pytest.raises(NotServed) as ended:
        Worker([leak], server=desk.address, space="shop", max_jobs=len(handing)).run()

    settled = [body for name, body in calls(desk) if name == "settle"]
    assert len(settled) == len(handing)
    left = [text for body in settled for text in texts(body)]
    left += [record.getMessage() for record in caplog.records]
    left += [str(ended.value), json.dumps(ended.value.details)]
    assert not [text for text in left if value.rstrip("\n") in text or str(tmp_path) in text]
