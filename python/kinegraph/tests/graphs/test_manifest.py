# SPDX-License-Identifier: Apache-2.0
"""The models of a manifest: that they are what their schema says."""

import shutil
import subprocess
from pathlib import Path

import pytest

from kinegraph import model
from kinegraph.graphs import manifest

# The folder of the generator's configuration, the models that it writes, and their base.
PYTHON = Path(__file__).parents[3]
MODEL = Path(manifest.__file__)
BASE = Path(model.__file__)


@pytest.mark.parametrize(
    ("there", "planted", "exits"),
    [("", "", 0), ("    port: Annotated", "    gate: Annotated", 1)],
)
def test_a_model_that_the_schema_does_not_say_is_stale(
    tmp_path: Path, there: str, planted: str, exits: int
) -> None:
    """A model that was edited by hand, or left behind by a change of its schema, fails the check.

    Scenario: the generator checks a copy of the committed models with the manifest's profile,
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
        [command, "--profile", "manifest", "--check", "--output", copy], cwd=PYTHON, check=False
    )

    assert ran.returncode == exits
    assert copy.read_text(encoding="utf-8") == text
