# SPDX-License-Identifier: Apache-2.0
"""What `beat` and `settle` answer, read as the worker reads them and judged by their schema.

The reader of `settle`'s reply, in `serving`, and its definition, which `SettleReplyRead` states,
are each written by hand; so each row of one table is read by the worker's reader and judged by
its definition in `contracts/schemas/worker.v1.json`, and the two agree on every row.
"""

import json

import jsonschema
import pytest
from pydantic import JsonValue, ValidationError
from schemas import definition, validate

from kinegraph import serving
from kinegraph.runs.calls import (
    BeatReply,
    BeatVerdict,
    SettleReplyAccepted,
    SettleReplyEnded,
    SettleReplyLater,
    SettleReplyViolated,
)

# A violation, as `settle` answers one.
VIOLATION: dict[str, JsonValue] = {"at": "/refund", "expected": "text", "found": "number"}

# `violated`, with a member more at the reply and in its violation.
VIOLATED: dict[str, JsonValue] = {
    "verdict": "violated",
    "violation": {**VIOLATION, "later": 1},
    "later": {"a": 1},
}


def taken(defined: str, value: JsonValue) -> bool:
    """Returns whether one definition of the worker's schema, read alone, takes a value."""
    try:
        validate(value, definition("worker.v1.json", defined))
    except jsonschema.ValidationError:
        return False
    return True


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
    violation; `accepted` beside a violation; `violated`, with a member more at the reply and in
    its violation and a kind of value found `date`; then `violated` with no violation, with one
    whose place is no pointer, with no `found`, with `found` 3, and with a violation that is a
    text; `verdict` 1, null and a list, no `verdict` at all, and a whole reply written as a list,
    for both.

    Expected behavior:
    - each row that is taken passes its definition and is read;
    - each other row fails its definition and is refused by its reader.
    """
    assert taken(defined, reply) is taken_and_read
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
