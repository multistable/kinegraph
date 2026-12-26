# SPDX-License-Identifier: Apache-2.0
"""Reads what the program says of itself by the client's model, and prints the model.

`read.py <file>` reads the description of the program that `<file>` holds, what `kinegraph
describe` gives under `program`. The release runs it by the Python that the client's built wheel
is installed in; the checks of every change read it with the client's source, so a change that
renames or removes what it names is refused where it is made.
"""

import sys
from pathlib import Path

from kinegraph.formats.describe import Program


def main() -> None:
    """Reads the file that the command line names, and prints its model."""
    (said,) = sys.argv[1:]
    program = Program.model_validate_json(Path(said).read_text(encoding="utf-8"))
    sys.stdout.write(f"{program}\n")


if __name__ == "__main__":
    main()
