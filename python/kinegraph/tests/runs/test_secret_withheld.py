# SPDX-License-Identifier: Apache-2.0
"""Law 17's suite of the worker's library: no secret's value leaves a worker (foundations L17).

Withholding finds a value as it was given, of four characters or more, and where values overlap
in a text, all that they cover is withheld as one (worker §2). The suite holds that rule over
generated values and bodies, against the rule written here on its own. It also gives a kind's
code values of every sort, and the code puts each into what it gives back: a text,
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
from hypothesis import HealthCheck, assume, event, example, given, settings
from hypothesis import strategies as st
from jobs import ENDING, by_call, calls, job, jobs
from pydantic import BaseModel, ConfigDict, JsonValue
from shop import handed

from kinegraph import Example, Job, NotServed, StatedFailure, Takes, Worker, effect
from kinegraph.runs.calls import Failure, SettleFailure, SettleResult
from kinegraph.runs.secret import withheld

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


# What a value is made of: letters, and characters that JSON writes with an escape or that are
# outside ASCII, and none of the stand-in's, so that no value is found in what is put in.
LETTERS = 'abcxyz"\\\n\t\x00\u00e9\U0001f511 '

# The stand-in that the page names.
STAND_IN_TEXT = "[withheld]"


def by_the_page(text: str, values: list[str]) -> str:
    """Returns a text withheld by the page's rule, written on its own (worker §2).

    Every position that a value of four characters or more covers, where it stands as it was
    given, is marked, and two neighbouring positions are joined where one place of a value covers
    both. Each run of marked positions that are joined is one stand-in; the rest is kept.
    """
    covered = [False] * len(text)
    joined = [False] * len(text)
    for value in values:
        if len(value) < len("four"):
            continue
        for at in range(len(text) - len(value) + 1):
            if text[at : at + len(value)] == value:
                for inside in range(at, at + len(value)):
                    covered[inside] = True
                    joined[inside] = joined[inside] or inside > at
    kept: list[str] = []
    for at, character in enumerate(text):
        if not covered[at]:
            kept.append(character)
        elif not (at > 0 and covered[at - 1] and joined[at]):
            kept.append(STAND_IN_TEXT)
    return "".join(kept)


def walked(value: JsonValue, values: list[str]) -> JsonValue:
    """Returns a JSON value with each of its texts and keys withheld by the page's rule."""
    if isinstance(value, str):
        return by_the_page(value, values)
    if isinstance(value, list):
        return [walked(item, values) for item in value]
    if isinstance(value, dict):
        return {by_the_page(key, values): walked(item, values) for key, item in value.items()}
    return value


@st.composite
def secrets_and_bodies(draw: st.DrawFn) -> tuple[list[str], SettleResult | SettleFailure]:
    """Draws values and a body whose texts and keys are made of them.

    The values are cut from one text, so that they overlap, touch and hold one another, and the
    body's texts are made of them, of the text and of other letters.
    """
    whole = draw(st.text(LETTERS[:4] + LETTERS[6:9], min_size=4, max_size=10))
    cuts = st.tuples(st.integers(0, len(whole) - 4), st.integers(4, len(whole))).map(
        lambda cut: whole[cut[0] : cut[0] + cut[1]]
    )
    short = st.text(LETTERS, min_size=1, max_size=3)
    values = draw(st.lists(st.one_of(cuts, cuts, short), min_size=1, max_size=4))
    piece = st.one_of(
        st.sampled_from([whole, *values]), st.sampled_from(values), st.text(LETTERS, max_size=3)
    )
    text = st.lists(piece, min_size=1, max_size=3).map("".join)
    tree: st.SearchStrategy[JsonValue] = st.recursive(
        st.one_of(text, text, text, st.integers(), st.booleans(), st.none()),
        lambda inner: st.lists(inner, max_size=3) | st.dictionaries(text, inner, max_size=3),
        max_leaves=5,
    )
    result = draw(tree)
    if draw(st.booleans()):
        return values, SettleResult(protocol=1, key="k1", attempt=1, result=result)
    details: dict[str, JsonValue] = draw(st.dictionaries(text, tree, max_size=3))
    failure = Failure(type="shop.leaked", message=draw(text), details=details, retryable=False)
    return values, SettleFailure(protocol=1, key="k1", attempt=1, failure=failure)


def shapes(values: list[str], body: dict[str, JsonValue]) -> list[str]:
    """Returns the shapes among the values that the property met, to count them."""
    long = [value for value in values if len(value) >= len("four")]
    met = [
        name
        for name, seen in [
            ("one inside another", any(a != b and a in b for a in long for b in long)),
            (
                "two that overlap",
                any(a[-n:] == b[:n] and a != b for a in long for b in long for n in range(1, 4)),
            ),
            ("a value twice", any(t.count(v) > 1 for v in long for t in texts(body))),
            ("two that touch", any(a + b in t for a in long for b in long for t in texts(body))),
        ]
        if seen
    ]
    return met or ["none of them"]


def said(result: JsonValue) -> SettleResult:
    """Returns a body of `settle` that settles with the result given."""
    return SettleResult(protocol=1, key="k1", attempt=1, result=result)


@settings(database=None, deadline=None, derandomize=True, max_examples=120)
@example((["abcd", "cdxy"], said("abcdxy")))  # two that overlap in the middle
@example((["abcx", "bcxy"], said({"abcxy": "-"})))  # the same, in a key
@example((["abcd", "xyab"], said("abcdxyabcd")))  # two that touch, then overlap
@example((["abcd"], said(["abcd abcd", "abcdabcd"])))  # a value twice, apart and touching
@example((["abcxyz", "abcx", "bcxy", "cxyz"], said("abcxyz")))  # a prefix, an inside, a suffix
@given(secrets_and_bodies())
def test_withholding_is_the_pages_rule_over_any_body(
    made: tuple[list[str], SettleResult | SettleFailure],
) -> None:
    """What leaves is the body with every stretch that the values cover withheld as one.

    Scenario: values cut from one text, so that one is a prefix, a suffix or the inside of
    another, two overlap in the middle, two touch, and a value stands more than once, and a
    result or a failure whose texts and keys, at any depth, are made of them and of other letters.

    Expected behavior:
    - each text and key of the result or the failure is as the page's rule, written here on its
      own, withholds it: each stretch that overlapping values cover is one stand-in, and values
      that only touch are a stand-in each;
    - no value of four characters or more is left in any text or key;
    - a body with no such value in any text is as it was.
    """
    values, body = made
    written = json.loads(body.written())
    for name in shapes(values, written):
        event(name)
    part = "result" if "result" in written else "failure"

    left = withheld(body, values)

    assert left == {**written, part: walked(written[part], values)}
    long = [value for value in values if len(value) >= len("four")]
    assert [text for text in texts(left[part]) if any(value in text for value in long)] == []
    if not [text for text in texts(written[part]) if any(value in text for value in long)]:
        assert left == written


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
    derandomize=True,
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
    in a raised `StatedFailure`, and a fourth that reads a secret with no file; every settlement is
    answered `accepted`, and the next `take` is refused for good. The key is of each sort.

    Expected behavior:
    - each of the four jobs is settled once;
    - no body of `settle`, as the test server read it, holds the key in a text or a key, nor the
      folder's path;
    - no line that any logger was given holds either, and neither the text of the error that
      `run()` ends with nor a text or a key of its details.
    """
    (tmp_path / "shop").mkdir()
    (tmp_path / "shop" / "shop_key").write_text(value, encoding="utf-8", newline="")
    monkeypatch.setenv("KINEGRAPH_SECRETS", str(tmp_path))
    monkeypatch.setattr("sys.argv", ["worker"])
    handing = [
        job(f"k{at}", "shop.leak@1", config={"mode": mode, "key": None}, reads=[(name, "/key")])
        for at, (mode, name) in enumerate(
            [
                ("result", "shop_key"),
                ("crash", "shop_key"),
                ("stated", "shop_key"),
                ("result", "none_key"),
            ]
        )
    ]
    accepted = answered(200, {"verdict": "accepted"})
    desk.replies += by_call(take=[jobs(*handing), ENDING], settle=[accepted] * len(handing))
    caplog.set_level(logging.DEBUG)

    with pytest.raises(NotServed) as ended:
        Worker([leak], server=desk.address, space="shop", max_jobs=len(handing)).run()

    settled = [body for name, body in calls(desk) if name == "settle" and isinstance(body, dict)]
    assert sorted(str(body["key"]) for body in settled) == ["k0", "k1", "k2", "k3"]
    left = [text for body in settled for text in texts(body)]
    left += [record.getMessage() for record in caplog.records]
    left += [str(ended.value), *texts(dict(ended.value.details or {}))]
    assert not [text for text in left if value.rstrip("\n") in text or str(tmp_path) in text]
