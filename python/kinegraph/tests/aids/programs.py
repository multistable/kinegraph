# SPDX-License-Identifier: Apache-2.0
"""How a program's text, which each test file holds, is written and run in a process of its own.

It holds the environment that the program runs in too.

The program reads the package from its source and the aids by their modules' names, as the tests
do, and is told none of kinegraph's variables of this environment.
"""

import os
import sys
from pathlib import Path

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
