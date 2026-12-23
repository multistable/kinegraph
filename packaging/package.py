# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors.
# /// script
# requires-python = ">=3.11"
# ///
"""Packs the program, built once for a platform, into each of its packages.

Run with `uv run --no-project packaging/package.py <command>`:

- `platform --target T --binary B --notices N --out D` writes, from the binary
  B built for T and the notices N, the archive, the wheel and the npm package into D. hatchling
  writes the wheel, so this command runs with the interpreter of an environment
  installed from `wheel/build.txt`.
- `check-wheel FILE...` checks each file PyPI receives against the one list
  of what it may hold, by its name: a platform's wheel, and its tags against
  PyPI's own rule; every such file is checked so when it is written, and again
  where it is run.
- `version` prints, as JSON, the workspace's version, PyPI's spelling of it, the
  project on PyPI and the repository.
- `runtime python|client-python` prints the exact Python that `release.toml` pins to
  build the wheel with, or the lowest that the Python client states, which its proof installs.
- `image-fetch` fetches what the image's build asks a registry for, and
  nothing else: the builder, `kinegraph-image`, made again from the pinned
  BuildKit, and the pinned base. Safe to run again after a failure; CI runs it
  up to three times.
- `image --archives A --out D` builds the image of the Linux archives in A
  twice, by `docker buildx` of the pinned version and the builder that
  `image-fetch` made, and asks no registry. Each build is held to the image
  that is stated (one index of `linux/amd64`, running as `65532:65532` from
  `/kinegraph`, the program of its archive in A, byte for byte, and its licence
  files under `/usr/share/doc/kinegraph/`), and packed; it refuses unless the
  two packs are the same bytes. It writes the first into D as
  `kinegraph-<version>-image.oci.tar` and its index as
  `kinegraph-<version>-image-index.json`, whose SHA-256 is the image's digest,
  and prints the SHA-256 of each. The image names the checkout's commit, and
  every file it writes takes that commit's time.
- `image-pushed --index I` refuses unless what standard input holds, the
  index a registry gives back for the image pushed, is the index I, byte for
  byte, and prints its digest.
- `image-pin base|buildkit|buildx` prints the image's base or BuildKit, by
  digest, or the version of `buildx` that builds it.
- `image-name archive|index` prints the name of the image's layout, as one
  tar, or of its index.
- `matrix [--musl]` prints the platforms as a job's matrix: each target, the
  runner that runs it and the one that builds it, and its wheel's name; with
  `--musl`, the Linux targets alone.
- `files` prints the name of every artefact that a release run makes, one a line.
- `sums --check S FILE...` refuses unless the `SHA256SUMS` S names each FILE with its
  SHA-256; a job that uploads or publishes runs it on each file first.
- `pin TOOL` prints the version of cargo-about, which writes the notices, or of
  cargo-cyclonedx, which writes the bills of materials.
- `boms --out D` writes into D the bill of materials of the program on each platform.
- `notices --page P --out F` writes into F the notices of every crate that the
  program links, by cargo-about, refuses them unless they name exactly the crates
  that it links on every platform, and only then adds the page's notices, P.
- `boms-cover --boms D` refuses bills that do not name exactly what each platform's
  binary links.
- `untagged STATUS` prints `untagged=true` or `untagged=false` from the status of
  `git ls-remote --exit-code` for the version's tag, and refuses any other status.
- `stable` prints `stable=true` when the version has no pre-release part, which a push
  to `main` publishes, and `stable=false` otherwise.
- `npm-files` prints every file that npm takes, in the order of its upload.
- `client --out D` writes into D the Python client's source distribution, and its
  wheel built from it.
- `typescript-client --emitted E --out D` writes into D the TypeScript client's
  package, from what the compiler emitted into E.
- `client-file wheel|sdist|typescript` prints the name of one of the clients' files.
- `pypi-files` prints every file that PyPI takes, in the order of its upload.
- `pypi-action image|digest` prints the image of the action that uploads to PyPI, by
  its tag, or the digest that tag must give.
- `pypi-action check` refuses unless what standard input holds, the image's manifest
  as `skopeo inspect --raw` gives it, has the digest that `release.toml` holds, and
  refuses empty input as an image not read.
- `chooser --notices N --out D` writes into D the npm package that chooses among the
  platforms' packages.
- `npm-tag` prints the dist-tag that npm takes the version under.
- `npm-name PACKAGE` and `npm-file PACKAGE` print the name on npm, or the file, of a
  platform's package, or of the one that chooses.
- `dev-tag COMMIT` prints the tag of the development build of a full commit id.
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
import hashlib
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
from producer.bills import boms, boms_cover, notices
from producer.binaries import meets_tags
from producer.cases import self_check
from producer.clients import pypi_action_checked, python_client, typescript_client
from producer.image import build as image_build
from producer.image import docker, head
from producer.image import fetch as image_fetch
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
    elif args.command == "pypi-action" and args.name == "check":
        print(pypi_action_checked(release, sys.stdin.buffer.read()))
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
    """Writes the bills of materials, or the notices held to what is linked, or holds the
    bills to it."""
    if args.command == "boms":
        for written in boms(release, args.out):
            print(written)
    elif args.command == "notices":
        notices(release, args.page, args.out)
    else:
        boms_cover(release, args.boms)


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
    commands.add_parser("image-fetch")
    image = commands.add_parser("image")
    image.add_argument("--archives", required=True, type=Path)
    image.add_argument("--out", required=True, type=Path)
    commands.add_parser("image-pushed").add_argument("--index", required=True, type=Path)
    commands.add_parser("image-pin").add_argument("name", choices=["base", "buildkit", "buildx"])
    commands.add_parser("image-name").add_argument("name", choices=["archive", "index"])
    commands.add_parser("runtime").add_argument("name", choices=["python", "client-python"])
    commands.add_parser("pin").add_argument("name", choices=["cargo-about", "cargo-cyclonedx"])
    commands.add_parser("boms").add_argument("--out", required=True, type=Path)
    written = commands.add_parser("notices")
    written.add_argument("--page", required=True, type=Path)
    written.add_argument("--out", required=True, type=Path)
    commands.add_parser("boms-cover").add_argument("--boms", required=True, type=Path)
    commands.add_parser("matrix").add_argument("--musl", action="store_true")
    commands.add_parser("files")
    commands.add_parser("client").add_argument("--out", required=True, type=Path)
    typed = commands.add_parser("typescript-client")
    typed.add_argument("--emitted", required=True, type=Path)
    typed.add_argument("--out", required=True, type=Path)
    commands.add_parser("pypi-action").add_argument("name", choices=["image", "digest", "check"])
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
    elif args.command == "image-fetch":
        image_fetch(release, docker)
    elif args.command == "image":
        for written in image_build(release, args.archives, args.out, commit=head(), run=docker):
            print(f"{hashlib.sha256(written.read_bytes()).hexdigest()}  {written}")
    elif args.command == "image-pushed":
        digest = image_pushed(args.index, sys.stdin.buffer.read())
        print(f"the registry holds {digest}, the image that was packed")
    elif args.command in ("boms", "notices", "boms-cover"):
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
