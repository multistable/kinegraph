# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors, without the
# commands of a release: its plan, its crates, its npm packages, its Python client,
# its bills of materials and notices, and the licences of its tools.
# /// script
# requires-python = ">=3.11"
# ///
"""Packs the program, built once for a platform, into each of its packages.

Run with `uv run --no-project packaging/package.py <command>`:

- `platform --target T --binary B --out D` writes, from the binary B built
  for T, the archive and the wheel into D. hatchling writes the wheel, so this
  command runs with the interpreter of an environment installed from
  `wheel/build.txt`.
- `check-wheel FILE...` checks each file PyPI receives against the one list
  of what it may hold, by its name: a platform's wheel, and its tags against
  PyPI's own rule; every such file is checked so when it is written, and again
  where it is run.
- `runtime python` prints the exact Python that `release.toml` pins to build the
  wheel with.
- `check` runs the producer's own cases.

Every artefact takes the version of the workspace, `version` of
`[workspace.package]` in the root `Cargo.toml`, in one of the forms of
`VERSION`, and its names from `release.toml`; nothing here states either. The
standard library only, but for the wheels, which hatchling writes from the
lock's environment through `wheel/hatch_build.py`; every file it writes is the
same for the same input, byte for byte, whatever machine writes it, and each of
hatchling's files is built twice and refused unless both builds are the same
bytes.
"""

import sys

if sys.version_info < (3, 11):
    sys.exit("package.py needs Python 3.11 or later, which reads TOML.")

import argparse
import importlib.util
from pathlib import Path


def own(name: str):
    """Loads `name`, a module beside this script or a folder of modules, from
    this script's own folder alone, by a path made from this file's: never
    from the working directory, the environment or a site's packages, which
    `python3 -I` leaves out and which this path does not search. It writes
    no cache beside the module, so that a run leaves the tree as it was."""
    sys.dont_write_bytecode = True
    folder = Path(__file__).resolve().parent
    package = (folder / name).is_dir()
    path = folder / name / "__init__.py" if package else folder / f"{name}.py"
    spec = importlib.util.spec_from_file_location(
        name, path, submodule_search_locations=[str(folder / name)] if package else None
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


own("producer")
from producer.archives import archive
from producer.binaries import meets_tags
from producer.cases import self_check
from producer.release import Release
from producer.wheels import check_wheels, wheel


def main() -> None:
    parser = argparse.ArgumentParser(prog="package.py", description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    platform = commands.add_parser("platform")
    platform.add_argument("--target", required=True)
    platform.add_argument("--binary", required=True, type=Path)
    platform.add_argument("--out", required=True, type=Path)
    commands.add_parser("check-wheel").add_argument("files", nargs="+", type=Path)
    commands.add_parser("check")
    commands.add_parser("runtime").add_argument("name", choices=["python"])
    args = parser.parse_args()

    release = Release()
    if args.command == "check-wheel":
        check_wheels(release, args.files)
    elif args.command == "check":
        self_check(release)
    elif args.command == "runtime":
        print(release.python)
    else:
        found = release.platform(args.target)
        binary = args.binary.read_bytes()
        meets_tags(found, binary)
        print(archive(release, args.target, binary, args.out))
        print(wheel(release, found, binary, args.out))


if __name__ == "__main__":
    main()
