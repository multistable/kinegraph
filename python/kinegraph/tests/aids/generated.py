# SPDX-License-Identifier: Apache-2.0
"""The generator's check of a model that is written from its schema, run over a copy of it.

Each model's test file plants a fault in a copy of the committed model and runs the check over the
copy, which stands where the model stands in the package, beside its base and under a copy of the
settings, as the formatter sorts an import by the files that it finds.
"""

import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path

from kinegraph.formats import model

# The folder of the generator's settings, and the base of the models that it writes.
PYTHON = Path(__file__).parents[3]
BASE = Path(model.__file__)


@dataclass(frozen=True)
class Checked:
    """What the check did with a copy: its exit code, and whether it left the copy as it was."""

    exits: int
    left: bool


def checked(
    tmp_path: Path, written: Path, profile: str | None, there: str, planted: str
) -> Checked:
    """Returns what the check of `profile`, or of the default settings, did with a copy of a model.

    The copy is the model at `written` with the first `there` in it replaced with `planted`.
    """
    shutil.copy(PYTHON / "pyproject.toml", tmp_path)
    copy = tmp_path / written.relative_to(PYTHON)
    copy.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(BASE, tmp_path / BASE.relative_to(PYTHON))
    text = written.read_text(encoding="utf-8").replace(there, planted, 1)
    copy.write_text(text, encoding="utf-8")
    command = shutil.which("datamodel-codegen")
    assert command is not None
    chosen = [] if profile is None else ["--profile", profile]

    ran = subprocess.run([command, *chosen, "--check", "--output", copy], cwd=PYTHON, check=False)

    return Checked(exits=ran.returncode, left=copy.read_text(encoding="utf-8") == text)
