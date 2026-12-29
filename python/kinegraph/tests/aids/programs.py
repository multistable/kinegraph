# SPDX-License-Identifier: Apache-2.0
"""How a program's text, which each test file holds, is written and run in a process of its own.

It holds the environment that the program runs in too, and what hides a module from it.

The program reads the package from its source and the aids by their modules' names, as the tests
do, and is told none of kinegraph's variables of this environment.
"""

import os
import sys
from collections.abc import Sequence
from importlib.abc import MetaPathFinder
from importlib.machinery import ModuleSpec
from pathlib import Path
from types import ModuleType

# The folder of the tests.
TESTS = Path(__file__).parents[1]


def program(tmp_path: Path, text: str, *arguments: str) -> list[str]:
    """Writes a program's text in the test's folder, and returns the words that run it."""
    written = tmp_path / "worker.py"
    written.write_text(text, encoding="utf-8")
    return [sys.executable, str(written), *arguments]


def environment(**variables: str) -> dict[str, str]:
    """Returns the environment of a program, with the variables given set in it.

    It is this one but for kinegraph's variables, with the aids and the package's source on
    `PYTHONPATH`.
    """
    return {
        **{name: value for name, value in os.environ.items() if not name.startswith("KINEGRAPH_")},
        "PYTHONPATH": os.pathsep.join([str(TESTS / "aids"), str(TESTS.parent / "src")]),
        **variables,
    }


class Hidden(MetaPathFinder):
    """What finds no module of one name, nor any under it, as where it is not installed."""

    def __init__(self, top: str) -> None:
        """Hides the top module of a name."""
        self._top = top

    def find_spec(
        self, fullname: str, _path: Sequence[str] | None, _target: ModuleType | None = None, /
    ) -> ModuleSpec | None:
        """Raises what Python raises of a module that is not there, or leaves it to be found."""
        if fullname.partition(".")[0] == self._top:
            why = f"No module named {fullname!r}"
            raise ModuleNotFoundError(why, name=fullname)
        return None


def hide(top: str) -> None:
    """Hides a module that is not loaded from the program that calls this, for as long as it runs.

    It is for a program in a process of its own, before it loads anything of the module.
    """
    sys.meta_path.insert(0, Hidden(top))
