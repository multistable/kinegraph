# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors, without the
# commands that only its release runs: `bundles` and `attestations`, `crates`,
# `manifests`, `answer` and `installed`, `notices-name`, `steady-bom` and
# `bom-folder`, `build-licences` and `npm-can-publish`.
# /// script
# requires-python = ">=3.11"
# ///
"""Packs the program, built once for a platform, into each of its packages.

Run with `uv run --no-project packaging/package.py <command>`:

- `platform --target T --binary B --notices N --out D` writes, from the binary
  B built for T and the notices N, the archive and the wheel into D. hatchling
  writes the wheel, so this command runs with the interpreter of an environment
  installed from `wheel/build.txt`.
- `check-wheel FILE...` checks each file PyPI receives against the one list
  of what it may hold, by its name: a platform's wheel, and its tags against
  PyPI's own rule; every such file is checked so when it is written, and again
  where it is run.
- `version` prints, as JSON, the workspace's version, PyPI's spelling of it, the
  project on PyPI and the repository.
- `runtime python` prints the exact Python that `release.toml` pins to build the
  wheel with.
- `image-context --archives A --out D` writes into D the image's build
  context: `image/Containerfile`, the program of each Linux archive in A
  as `kinegraph-<architecture>`, its bytes as the archive holds them, and the
  first archive's licence files.
- `image-pack --layout L --archives A --out D` holds the OCI layout L that
  `docker buildx` wrote to the image that is stated (one index of
  `linux/amd64`, running as `65532:65532` from `/kinegraph`, the program of its
  archive in A, byte for byte, and its licence files under
  `/usr/share/doc/kinegraph/`) and writes it into D as
  `kinegraph-<version>-image.oci.tar`, the same bytes on any machine, and its
  index as `kinegraph-<version>-image-index.json`, whose SHA-256 is the image's
  digest.
- `image-pushed --index I` refuses unless what standard input holds, the
  index a registry gives back for the image pushed, is the index I, byte for
  byte, and prints its digest.
- `image-pin base|buildkit|buildx` prints the image's base or BuildKit, by
  digest, or the version of `buildx` that builds it.
- `image-name archive|index` prints the name of the image's layout, as one
  tar, or of its index.
- `matrix [--musl]` prints the platforms as a job's matrix: each target, its
  runner and its wheel's name; with `--musl`, the Linux targets alone.
- `files` prints the name of every artefact that a release run makes, one a line.
- `sums --check S FILE...` refuses unless the `SHA256SUMS` S names each FILE with its
  SHA-256; a job that uploads or publishes runs it on each file first.
- `pin TOOL` prints the version of cargo-about, which writes the notices, or of
  cargo-cyclonedx, which writes the bills of materials.
- `boms --out D` writes into D the bill of materials of the program on each platform.
- `notices-cover --notices F --boms D` refuses notices that do not name exactly the
  crates the program links, and bills that do not name exactly what each platform's
  binary links.
- `untagged STATUS` prints `untagged=true` or `untagged=false` from the status of
  `git ls-remote --exit-code` for the version's tag, and refuses any other status.
- `stable` prints `stable=true` when the version has no pre-release part, which a push
  to `main` publishes, and `stable=false` otherwise.
- `npm-files` prints every file that npm takes, in the order of its upload.
- `check` runs the producer's own cases, and those of the gate, `gate.py`.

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
import json
from pathlib import Path
from types import ModuleType


def own(name: str) -> ModuleType:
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
    if spec is None or spec.loader is None:
        sys.exit(f"package.py: `{path}` is no module of Python's.")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


own("producer")
from producer import sums
from producer.archives import archive
from producer.bills import boms, notices_cover
from producer.binaries import meets_tags
from producer.cases import self_check
from producer.clients import python_client, typescript_client
from producer.image import context as image_context
from producer.image import pack as image_pack
from producer.image import pushed as image_pushed
from producer.npm import chooser, platform_package
from producer.release import Release
from producer.wheels import check_wheels, wheel

# The clients' files, in the order of `Release.client_files`.
CLIENT_FILES = ("wheel", "sdist", "typescript")
CLIENT_COMMANDS = (
    "client",
    "typescript-client",
    "pypi-action",
    "client-file",
    "pypi-files",
    "npm-files",
    "chooser",
    "npm-tag",
    "npm-name",
    "npm-file",
)


def clients(release: Release, args: argparse.Namespace) -> None:
    """What the commands of the two clients, of PyPI's files and of npm's write or print."""
    if args.command == "client":
        for written in python_client(release, args.out):
            print(written)
    elif args.command == "typescript-client":
        print(typescript_client(release, args.emitted, args.out))
    elif args.command == "pypi-action":
        print(release.pypi_action[args.name])
    elif args.command == "client-file":
        print(release.client_files()[CLIENT_FILES.index(args.name)])
    elif args.command == "chooser":
        release.notices = args.notices.read_bytes()
        print(chooser(release, args.out))
    elif args.command == "npm-tag":
        print(release.npm_tag())
    elif args.command in ("npm-name", "npm-file"):
        chosen = args.package == "chooser"
        platform = None if chosen else release.platform(args.package)["npm"]
        print(
            release.npm_name(platform) if args.command == "npm-name" else release.npm_file(platform)
        )
    elif args.command == "npm-files":
        print("\n".join(sums.npm_files(release)))
    else:
        print("\n".join(sums.pypi_files(release)))


def release_lists(release: Release, args: argparse.Namespace) -> None:
    """What `matrix`, `files` and `sums` print, or the refusal of `sums`; and the clients'."""
    if args.command in CLIENT_COMMANDS:
        clients(release, args)
        return
    if args.command == "matrix":
        print(sums.matrix(release, musl=args.musl))
    elif args.command == "files":
        print("\n".join(sums.files(release)))
    elif args.command == "dev-tag":
        print(sums.dev_tag(args.commit))
    elif args.command == "untagged":
        print(sums.untagged(args.status))
    elif args.command == "stable":
        print(sums.stable(release.version))
    else:
        problems = sums.unsummed(args.check, args.files)
        for problem in problems:
            print(f"package.py: {problem}")
        if problems:
            sys.exit(1)
        print(f"each file is named in `{args.check.name}` with its SHA-256")


def named(release: Release, command: str, name: str) -> str:
    """What one of the commands that print one value from the release prints."""
    if command == "image-pin":
        return release.image[name]
    if command == "image-name":
        return release.image_archive() if name == "archive" else release.image_index()
    if command == "pin":
        return release.cargo_about if name == "cargo-about" else release.cargo_cyclonedx
    return release.client_python if name == "client-python" else release.python


def bills(release: Release, args: argparse.Namespace) -> None:
    """Writes the bills of materials, or holds the notices and the bills to what is linked."""
    if args.command == "boms":
        for written in boms(release, args.out):
            print(written)
    else:
        notices_cover(release, args.notices, args.boms)


def commands_of() -> argparse.ArgumentParser:
    """The command line's commands and their arguments."""
    says = (__doc__ or "").partition("\n")[0]
    parser = argparse.ArgumentParser(prog="package.py", description=says)
    commands = parser.add_subparsers(dest="command", required=True)
    platform = commands.add_parser("platform")
    platform.add_argument("--target", required=True)
    platform.add_argument("--binary", required=True, type=Path)
    platform.add_argument("--notices", required=True, type=Path)
    platform.add_argument("--out", required=True, type=Path)
    commands.add_parser("check-wheel").add_argument("files", nargs="+", type=Path)
    commands.add_parser("check")
    commands.add_parser("version")
    image = commands.add_parser("image-context")
    image.add_argument("--archives", required=True, type=Path)
    image.add_argument("--out", required=True, type=Path)
    packed = commands.add_parser("image-pack")
    packed.add_argument("--layout", required=True, type=Path)
    packed.add_argument("--archives", required=True, type=Path)
    packed.add_argument("--out", required=True, type=Path)
    commands.add_parser("image-pushed").add_argument("--index", required=True, type=Path)
    commands.add_parser("image-pin").add_argument("name", choices=["base", "buildkit", "buildx"])
    commands.add_parser("image-name").add_argument("name", choices=["archive", "index"])
    commands.add_parser("runtime").add_argument("name", choices=["python", "client-python"])
    commands.add_parser("pin").add_argument("name", choices=["cargo-about", "cargo-cyclonedx"])
    commands.add_parser("boms").add_argument("--out", required=True, type=Path)
    cover = commands.add_parser("notices-cover")
    cover.add_argument("--notices", required=True, type=Path)
    cover.add_argument("--boms", required=True, type=Path)
    commands.add_parser("matrix").add_argument("--musl", action="store_true")
    commands.add_parser("files")
    commands.add_parser("client").add_argument("--out", required=True, type=Path)
    typed = commands.add_parser("typescript-client")
    typed.add_argument("--emitted", required=True, type=Path)
    typed.add_argument("--out", required=True, type=Path)
    commands.add_parser("pypi-action").add_argument("name", choices=["image", "digest"])
    commands.add_parser("client-file").add_argument("name", choices=list(CLIENT_FILES))
    commands.add_parser("pypi-files")
    commands.add_parser("npm-files")
    packed = commands.add_parser("chooser")
    packed.add_argument("--notices", required=True, type=Path)
    packed.add_argument("--out", required=True, type=Path)
    commands.add_parser("npm-tag")
    commands.add_parser("npm-name").add_argument("package")
    commands.add_parser("npm-file").add_argument("package")
    commands.add_parser("dev-tag").add_argument("commit")
    commands.add_parser("untagged").add_argument("status", type=int)
    commands.add_parser("stable")
    summed = commands.add_parser("sums")
    summed.add_argument("--check", required=True, type=Path)
    summed.add_argument("files", nargs="+", type=Path)
    return parser


def check(release: Release) -> None:
    """Runs the gate's cases and the producer's, and exits 1 when one fails."""
    gated = own("gate").cases()
    self_check(release)
    if not gated:
        sys.exit(1)


def main() -> None:
    """Does what the command line asks for."""
    args = commands_of().parse_args()

    release = Release()
    if args.command == "check-wheel":
        check_wheels(release, args.files)
    elif args.command == "check":
        check(release)
    elif args.command == "image-context":
        for written in image_context(release, args.archives, args.out):
            print(written)
    elif args.command == "image-pack":
        for written in image_pack(release, args.layout, args.archives, args.out):
            print(written)
    elif args.command == "image-pushed":
        digest = image_pushed(args.index, sys.stdin.buffer.read())
        print(f"the registry holds {digest}, the image that was packed")
    elif args.command in ("boms", "notices-cover"):
        bills(release, args)
    elif args.command in (
        "matrix",
        "files",
        "sums",
        "dev-tag",
        "untagged",
        "stable",
        *CLIENT_COMMANDS,
    ):
        release_lists(release, args)
    elif args.command in ("image-pin", "image-name", "pin", "runtime"):
        print(named(release, args.command, getattr(args, "name", "")))
    elif args.command == "version":
        print(
            json.dumps(
                {
                    "version": release.version,
                    "python": release.python_version,
                    "project": release.project,
                    "repository": release.repository,
                }
            )
        )
    else:
        release.notices = args.notices.read_bytes()
        found = release.platform(args.target)
        binary = args.binary.read_bytes()
        meets_tags(found, binary)
        print(archive(release, args.target, binary, args.out))
        print(wheel(release, found, binary, args.out))
        print(platform_package(release, found, binary, args.out))


if __name__ == "__main__":
    main()
