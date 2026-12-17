# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors.
"""hatchling's build hook for the wheel of the program.

`package.py` writes a folder that holds the program, built once for one
platform, beside a `pyproject.toml` that names this hook with two settings:
`program`, the file of the program, and `tag`, the wheel's full tag. The hook
hands hatchling the program as the wheel's one script, kept byte for byte,
and the tag; hatchling writes `METADATA`, `WHEEL`, the licence files and
`RECORD`. The wheel holds no Python, so it is not pure.
"""

import stat
from pathlib import Path

from hatchling.builders.config import BuilderConfig
from hatchling.builders.hooks.plugin.interface import BuildHookInterface


class ProgramHook(BuildHookInterface[BuilderConfig]):
    """The hook, as hatchling knows it."""

    PLUGIN_NAME = "custom"

    # hatchling gives the version by this name.
    def initialize(self, version: str, build_data: dict[str, object]) -> None:  # noqa: ARG002
        """Gives hatchling the program and the tag, before it writes the wheel."""
        if self.target_name != "wheel":
            why = "hatch_build.py: only the wheel is built, never a source distribution."
            raise RuntimeError(why)
        program = Path(self.root) / self.config["program"]
        if not program.stat().st_mode & stat.S_IXUSR:
            why = f"hatch_build.py: `{program.name}` is not executable, and would be installed so."
            raise RuntimeError(why)
        build_data["pure_python"] = False
        build_data["tag"] = self.config["tag"]
        build_data["shared_scripts"] = {str(program): program.name}
