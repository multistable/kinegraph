# SPDX-License-Identifier: Apache-2.0
"""The models of a client's call `read`: what they write and read, and that they are current."""

import json
from pathlib import Path

import pytest
from generated import Checked, checked

from kinegraph.formats.runs import read
from kinegraph.formats.runs.read import Read, Record

# The model that the generator writes.
MODEL = Path(read.__file__)


def test_a_read_writes_what_its_caller_gives_and_leaves_out_the_rest() -> None:
    """A read's body holds the members that its caller gives, and none that it leaves out.

    Scenario: a read of the run `r1` is written alone, and again after the number 3, held for 60
    seconds.

    Expected behavior:
    - the first holds the run alone;
    - the second holds the run, the number and the seconds, as given.
    """
    whole = Read(run="r1")
    held = Read(run="r1", after=3, wait_seconds=60)

    assert json.loads(whole.written()) == {"run": "r1"}
    assert json.loads(held.written()) == {"run": "r1", "after": 3, "wait_seconds": 60}


def test_an_update_in_which_the_run_did_not_change_is_read_with_no_run() -> None:
    """An update that leaves the run's fields out, as they did not change after its number, is read.

    Scenario: a reply to `read` holds the number 4, each of the record's lists empty, and no run.

    Expected behavior:
    - it is read with the number 4, and with no run's fields.
    """
    lists = ("firings", "tokens", "messages", "receipts", "asked_jobs", "asked_approvals")
    empty = dict.fromkeys((*lists, "turn_summaries"), ())

    record = Record.model_validate_json(json.dumps({"number": 4, **empty}))

    assert (record.number, record.run) == (4, None)


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    number: Annotated[int, Field(ge=1, le=9007199254740991)]\n", "", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed model with the profile `read`, first as
    it is, then with a field taken out.

    Expected behavior:
    - the copy as it is passes;
    - the other fails, and the check leaves it as it was.
    """
    assert checked(tmp_path, MODEL, "read", there, planted) == Checked(exits=exits, left=True)
