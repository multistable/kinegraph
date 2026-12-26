# SPDX-License-Identifier: Apache-2.0
"""The models of a client's call `start`: what they write and read, and that they are current."""

import json
from pathlib import Path

import pytest
from generated import Checked, checked

from kinegraph.formats.runs import start
from kinegraph.formats.runs.start import Start, Started, StartVerdict

# The model that the generator writes.
MODEL = Path(start.__file__)


def test_a_start_writes_what_its_caller_gives_and_leaves_out_the_rest() -> None:
    """A start's body holds the members that its caller gives, and none that it leaves out.

    Scenario: a start of `refunds` is written with a key alone, and again with an event, labels and
    a trigger beside it.

    Expected behavior:
    - the first holds the workflow and the key alone;
    - the second holds each member given, as given.
    """
    keyed = Start(workflow="refunds", key="o1")
    whole = Start(
        workflow="refunds",
        event={"order": "o1"},
        key="o1",
        labels={"team": "billing"},
        trigger="on_start",
    )

    assert json.loads(keyed.written()) == {"workflow": "refunds", "key": "o1"}
    assert json.loads(whole.written()) == {
        "workflow": "refunds",
        "event": {"order": "o1"},
        "key": "o1",
        "labels": {"team": "billing"},
        "trigger": "on_start",
    }


@pytest.mark.parametrize(
    ("verdict", "read"),
    [("started", StartVerdict.started), ("duplicate", StartVerdict.duplicate), ("held", "held")],
)
def test_a_start_s_reply_reads_its_verdict_or_a_later_word_as_its_text(
    verdict: str, read: StartVerdict | str
) -> None:
    """A reply's verdict is read as this build's word, or as its text where a later build adds it.

    Scenario: a reply to `start` says `started`, `duplicate`, and `held`, a word that a later build
    adds, each with the run `r1`.

    Expected behavior:
    - each is read, with its run, and the later word as its text.
    """
    started = Started.model_validate_json(json.dumps({"verdict": verdict, "run": "r1"}))

    assert (started.verdict, started.run) == (read, "r1")


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    run: str\n", "", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed model with the profile `start`, first as
    it is, then with a field taken out.

    Expected behavior:
    - the copy as it is passes;
    - the other fails, and the check leaves it as it was.
    """
    assert checked(tmp_path, MODEL, "start", there, planted) == Checked(exits=exits, left=True)
