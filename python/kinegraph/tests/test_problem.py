# SPDX-License-Identifier: Apache-2.0
"""The models of a problem: that they are what their schema says."""

import shutil
import subprocess
from pathlib import Path

import pytest
from pydantic import ValidationError

from kinegraph import model, problem

# The folder of the generator's configuration, the models that it writes, and their base.
PYTHON = Path(__file__).parents[2]
MODEL = Path(problem.__file__)
BASE = Path(model.__file__)


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    fix: str", "    mend: str", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed models with the problem's profile,
    first as they are, then with a field renamed. The copy and its base stand where they stand in
    the package, under a copy of the settings, as the formatter sorts an import by the files it
    finds.

    Expected behavior:
    - the copy as it is passes;
    - the other fails, and the check leaves it as it was.
    """
    shutil.copy(PYTHON / "pyproject.toml", tmp_path)
    copy = tmp_path / MODEL.relative_to(PYTHON)
    copy.parent.mkdir(parents=True)
    shutil.copy(BASE, tmp_path / BASE.relative_to(PYTHON))
    text = MODEL.read_text(encoding="utf-8").replace(there, planted, 1)
    copy.write_text(text, encoding="utf-8")
    command = shutil.which("datamodel-codegen")
    assert command is not None

    ran = subprocess.run(
        [command, "--profile", "problem", "--check", "--output", copy], cwd=PYTHON, check=False
    )

    assert ran.returncode == exits
    assert copy.read_text(encoding="utf-8") == text


@pytest.mark.parametrize(
    "at",
    [
        pytest.param("", id="the-whole-body"),
        pytest.param("/rows/0/a~1b", id="a-pointer"),
        pytest.param("/a\n", id="a-line-feed-inside-a-token"),
    ],
)
def test_a_violation_is_at_a_json_pointer(at: str) -> None:
    """A violation's place is read as a JSON Pointer, a line feed inside a token among them.

    Scenario: a malformed body's details are read with a place each: the whole body, a pointer
    with an escaped slash, and one whose token ends with a line feed, as a token may hold one.

    Expected behavior:
    - each is taken as it is.
    """
    given = {"at": at, "expected": "a number", "found": "a text"}

    assert problem.MalformedDetails.model_validate(given).at == at


@pytest.mark.parametrize(
    "at",
    [
        pytest.param("\n", id="a-line-feed-alone"),
        pytest.param("rows", id="no-slash"),
        pytest.param("/a~2", id="an-escape-of-no-form"),
    ],
)
def test_a_place_that_is_not_a_whole_json_pointer_is_refused(at: str) -> None:
    """A violation's place that is not a JSON Pointer, the whole text, is refused.

    Scenario: a malformed body's details are read with a place each: a line feed alone, which
    the pattern read with Python's `re.search` would take, as its `$` matches before a line feed
    that ends the text; a text with no slash first; and an escape of no form.

    Expected behavior:
    - each is refused, as pydantic's `ValidationError`.
    """
    given = {"at": at, "expected": "a number", "found": "a text"}

    with pytest.raises(ValidationError):
        problem.MalformedDetails.model_validate(given)
