# SPDX-License-Identifier: Apache-2.0
"""The model of the description of the program: what it reads, and what its schema says."""

from pathlib import Path

import pytest
from generated import Checked, checked
from pydantic import ValidationError

from kinegraph.formats import describe
from kinegraph.formats.describe import Context, Program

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
    described = Program.model_validate_json(LINE)

    assert (described.name, described.version, described.licence) == (
        "kinegraph",
        "0.1.0-alpha.0",
        "Apache-2.0",
    )
    assert described.contexts == list(Context)
    assert described.model_dump_json() == LINE


def test_a_context_that_a_later_build_adds_reads_as_its_word() -> None:
    """A context that this build does not write reads as its word, and the others as before.

    The contexts are a set that no page calls closed, so a later build may add one, which a reader
    takes as a name (versions §2).

    Scenario: the line with the context `graphs` called `billing` is read.

    Expected behavior:
    - the fifth context reads as the text `billing`;
    - each other context equals its member of `Context` by `==`.
    """
    described = Program.model_validate_json(LINE.replace('"graphs"', '"billing"'))

    assert described.contexts[4] == "billing"
    assert [described.contexts[i] for i in (0, 1, 2, 3, 5)] == [
        Context.intake,
        Context.rehearsals,
        Context.runs,
        Context.releases,
        Context.access,
    ]


@pytest.mark.parametrize(
    ("there", "planted", "at"),
    [
        ('"version"', '"release"', ("version",)),
        ('"licence"', '"license"', ("licence",)),
    ],
)
def test_a_line_that_the_schema_refuses_is_refused(
    there: str, planted: str, at: tuple[str | int, ...]
) -> None:
    """A line without a field that the schema requires is refused.

    Scenario: one fault at a time is planted in the line: the field `version` is called `release`,
    and the field `licence` is called `license`.

    Expected behavior:
    - each is refused, with the one place of its fault.
    """
    with pytest.raises(ValidationError) as refused:
        Program.model_validate_json(LINE.replace(there, planted))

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
