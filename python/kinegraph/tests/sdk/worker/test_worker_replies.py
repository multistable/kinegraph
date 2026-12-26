# SPDX-License-Identifier: Apache-2.0
"""What `beat` and `settle` answer, read as the worker reads them and judged by their schema.

The reader of `settle`'s reply, in `serving`, and its definition, which `SettleReplyRead` states,
are each written by hand; so each row of one table is read by the worker's reader and judged by
its definition in `contracts/schemas/worker.v1.json`, and the two agree on every row. The cases
that the reader names by hand are held to the cases that the definition states.

Both replies are in one file, and the file stands beside the worker's tests: the worker reads
`beat`'s reply through its model and `settle`'s through `serving`, so each reader that the table
judges is the worker's, and one table judges both against one file, as the output crate's
`protocols/replies.rs` judges the Rust readers. It has no twin among the Rust worker's tests,
since that table is where the Rust readers are held to the same definitions.
"""

import json
from typing import get_args

import pytest
from pydantic import JsonValue, TypeAdapter, ValidationError
from schemas import complaint, schema
from typing_extensions import TypedDict

from kinegraph.formats.runs.calls import (
    BeatReply,
    BeatVerdict,
    SettleReplyAccepted,
    SettleReplyEnded,
    SettleReplyLater,
    SettleReplyViolated,
)
from kinegraph.sdk import serving

# A violation, as `settle` answers one.
VIOLATION: dict[str, JsonValue] = {"at": "/refund", "expected": "text", "found": "number"}

# `violated`, with a member more at the reply and in its violation.
VIOLATED: dict[str, JsonValue] = {
    "verdict": "violated",
    "violation": {**VIOLATION, "later": 1},
    "later": {"a": 1},
}


def read(defined: str, value: JsonValue) -> object | None:
    """Returns a reply as the worker reads it, by the definition that states it, or none."""
    given = json.dumps(value)
    try:
        if defined == "BeatReply":
            return BeatReply.model_validate_json(given, extra="ignore")
        return serving._SETTLED.validate_json(given, extra="ignore")  # noqa: SLF001 -- the worker's own reader  # pyright: ignore[reportPrivateUsage] -- the worker's own reader
    except ValidationError:
        return None


def violated(member: str, to: JsonValue | None) -> dict[str, JsonValue]:
    """Returns `violated` with a member of its violation set to a value, or left out for none."""
    violation = {**VIOLATION, member: to}
    return {
        "verdict": "violated",
        "violation": {name: held for name, held in violation.items() if held is not None},
    }


# Each reply of the table, by the definition that states it, and whether it is taken.
ROWS = [
    *[("BeatReply", {"verdict": verdict}, True) for verdict in ("go_on", "stop", "unknown")],
    *[("SettleReply", {"verdict": verdict}, True) for verdict in ("accepted", "ended", "unknown")],
    *[
        ("BeatReply", {"verdict": verdict, "later": {"a": 1}}, True)
        for verdict in ("go_on", "stop", "unknown")
    ],
    *[
        ("SettleReply", {"verdict": verdict, "later": {"a": 1}}, True)
        for verdict in ("accepted", "ended", "unknown")
    ],
    ("BeatReply", {"verdict": "pause"}, True),
    ("SettleReply", {"verdict": "pause"}, True),
    ("SettleReply", {"verdict": "pause", "violation": VIOLATION}, True),
    ("SettleReply", {"verdict": "accepted", "violation": VIOLATION}, True),
    ("SettleReply", {"verdict": "accepted", "violation": "a text"}, True),
    ("SettleReply", {"verdict": "pause", "violation": {"at": "key"}}, True),
    ("SettleReply", {"verdict": "violated", "violation": VIOLATION}, True),
    ("SettleReply", VIOLATED, True),
    ("SettleReply", violated("found", "date"), True),
    ("SettleReply", {"verdict": "violated"}, False),
    ("SettleReply", violated("at", "key"), False),
    ("SettleReply", violated("found", None), False),
    ("SettleReply", violated("found", 3), False),
    ("SettleReply", {"verdict": "violated", "violation": "a text"}, False),
    *[
        (defined, reply, False)
        for defined in ("BeatReply", "SettleReply")
        for reply in (
            {"verdict": 1},
            {"verdict": None},
            {"verdict": ["stop"]},
            {"later": "stop"},
            ["stop"],
        )
    ],
]


@pytest.mark.parametrize(("defined", "reply", "taken_and_read"), ROWS)
def test_the_reader_of_a_reply_and_its_definition_agree_on_every_row(
    defined: str, reply: JsonValue, *, taken_and_read: bool
) -> None:
    """The worker's reader of each reply of `beat` and `settle` and its definition agree.

    Scenario: each row is read by its reply's reader and judged by its definition, read alone:
    each known verdict, alone and with a member more; `pause` for both replies and beside a
    violation; `accepted` beside a violation, and beside one that is a text; `pause` beside a
    violation whose place is no pointer; `violated`, with a member more at the reply and in
    its violation and a kind of value found `date`; then `violated` with no violation, with one
    whose place is no pointer, with no `found`, with `found` 3, and with a violation that is a
    text; `verdict` 1, null and a list, no `verdict` at all, and a whole reply written as a list,
    for both.

    Expected behavior:
    - each row that is taken passes its definition and is read;
    - each other row fails its definition and is refused by its reader.
    """
    assert (complaint("worker.v1.json", defined, reply) is None) is taken_and_read
    assert (read(defined, reply) is not None) is taken_and_read


def test_a_reply_reads_as_its_case_and_a_later_verdict_as_its_word() -> None:
    """A reply reads as the case that its verdict names, and a verdict not known as its word.

    Scenario: `beat`'s reply `stop` with a member more and `pause` are read, and `settle`'s
    `ended`, `accepted` beside a violation, `violated` with a member more and found `date`, and
    `pause` beside a violation.

    Expected behavior:
    - `stop` equals this build's verdict, and `pause` is its text, which is no verdict of this
      build;
    - `ended` and `accepted` are their cases, `violated` holds its place and the word `date`, and
      `pause` is the later case, which holds its verdict alone.
    """
    stop = read("BeatReply", {"verdict": "stop", "later": 1})
    pause = read("BeatReply", {"verdict": "pause"})
    later = read("SettleReply", {"verdict": "pause", "violation": VIOLATION})
    dated = read("SettleReply", violated("found", "date"))

    assert isinstance(stop, BeatReply)
    assert stop.verdict == BeatVerdict.stop
    assert isinstance(pause, BeatReply)
    assert pause.verdict == "pause"
    assert pause.verdict not in {*BeatVerdict}
    assert read("SettleReply", {"verdict": "ended"}) == SettleReplyEnded(verdict="ended")
    accepted: JsonValue = {"verdict": "accepted", "violation": VIOLATION}
    assert read("SettleReply", accepted) == SettleReplyAccepted(verdict="accepted")
    assert isinstance(dated, SettleReplyViolated)
    assert (dated.violation.at, dated.violation.found) == ("/refund", "date")
    assert later == SettleReplyLater(verdict="pause")


class _Verdict(TypedDict, total=False):
    """What a case of `settle`'s reply states at `verdict`: its constant, if any."""

    const: str


class _Members(TypedDict):
    """The members of a case of `settle`'s reply, as the schema states them: its verdict."""

    verdict: _Verdict


class _Case(TypedDict):
    """A case of `settle`'s reply, as the schema states it: its title and its members."""

    title: str
    properties: _Members


# The cases of `settle`'s reply, as the schema states them.
_CASES: TypeAdapter[list[_Case]] = TypeAdapter(list[_Case])

# The definitions of a schema, each an object.
_DEFINITIONS: TypeAdapter[dict[str, dict[str, JsonValue]]] = TypeAdapter(
    dict[str, dict[str, JsonValue]]
)


def test_the_cases_that_the_reader_of_settles_reply_names_are_those_of_its_definition() -> None:
    """The cases of `settle`'s reply that `serving` names by hand are those its definition states.

    Scenario: the cases of `SettleReply` in `contracts/schemas/worker.v1.json` are read, each by
    its title and the verdict that it states as a constant, and set beside what `serving` names:
    the models of its union, and the case that each verdict of this build names; then a reply of
    each case's verdict, `pause` for the later case, is read beside a violation by the reader.

    Expected behavior:
    - the union holds a model of each case of the definition, named by its title, and no other;
    - each case that states a verdict is named by it, and the one that states none is the later
      case;
    - the reader reads each reply as the model of its case.
    """
    definitions = _DEFINITIONS.validate_python(schema("worker.v1.json")["$defs"])
    cases = _CASES.validate_python(definitions["SettleReply"]["anyOf"])
    stated = {case["title"]: case["properties"]["verdict"].get("const") for case in cases}
    union = get_args(serving._SettleReply)  # noqa: SLF001 -- the worker's own cases  # pyright: ignore[reportPrivateUsage] -- the worker's own cases
    named = serving._SETTLE_CASES  # noqa: SLF001 -- the worker's own cases  # pyright: ignore[reportPrivateUsage] -- the worker's own cases

    assert {model.__name__ for model in union} == set(stated)
    assert named == {verdict: title for title, verdict in stated.items() if verdict is not None}
    assert [title for title, verdict in stated.items() if verdict is None] == [
        SettleReplyLater.__name__
    ]
    for title, verdict in stated.items():
        reply: JsonValue = {"verdict": verdict or "pause", "violation": VIOLATION}
        assert type(read("SettleReply", reply)).__name__ == title
