# SPDX-License-Identifier: Apache-2.0
"""The model of the answer of `describe`: what it reads, and that it is what its schema says."""

from pathlib import Path

import pytest
from generated import Checked, checked
from pydantic import ValidationError

from kinegraph import describe
from kinegraph.describe import Context, Description

# The model that the generator writes.
MODEL = Path(describe.__file__)

# A line that the program prints.
LINE = (
    '{"name":"kinegraph","version":"0.1.0-alpha.0","licence":"Apache-2.0",'
    '"contexts":["intake","rehearsals","runs","releases","graphs","access"]}'
)


def test_the_model_reads_the_program_s_line_and_writes_it_again() -> None:
    """The model holds all that the program's line says.

    Scenario: a line that the program prints is read, and written again.

    Expected behavior:
    - the name, the version and the licence are those of the line;
    - the contexts are the six, in the line's order;
    - what is written is the line, byte for byte.
    """
    described = Description.model_validate_json(LINE)

    assert (described.name, described.version, described.licence) == (
        "kinegraph",
        "0.1.0-alpha.0",
        "Apache-2.0",
    )
    assert described.contexts == list(Context)
    assert described.model_dump_json() == LINE


@pytest.mark.parametrize(
    ("there", "planted", "at"),
    [
        ('"graphs"', '"billing"', ("contexts", 4)),
        ('"version"', '"release"', ("version",)),
        ('"licence"', '"license"', ("licence",)),
    ],
)
def test_a_line_that_the_schema_refuses_is_refused(
    there: str, planted: str, at: tuple[str | int, ...]
) -> None:
    """A line with a context that the schema lacks, or without a field that it requires, is refused.

    Scenario: one fault at a time is planted in the line: the context `graphs` is called `billing`,
    the field `version` is called `release`, and the field `licence` is called `license`.

    Expected behavior:
    - each is refused, with the one place of its fault.
    """
    with pytest.raises(ValidationError) as refused:
        Description.model_validate_json(LINE.replace(there, planted))

    assert [error["loc"] for error in refused.value.errors()] == [at]


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ('"runs"', '"run"', 1), ("    version: str\n", "", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed model with its default settings, first
    as it is, then with one fault at a time: a value changed, and a field taken out.

    Expected behavior:
    - the copy as it is passes;
    - each of the others fails, and the check leaves it as it was.
    """
    assert checked(tmp_path, MODEL, None, there, planted) == Checked(exits=exits, left=True)
