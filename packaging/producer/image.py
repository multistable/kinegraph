# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors. The image
# holds one platform today, the one that CI builds, and munus's holds two. An index
# that names two images for one platform is refused here, and not there.
"""The container image, from its build context to the digest that a registry holds.

The context is made from the Linux archives. The pinned builder, which `fetch` makes, builds
it twice into OCI layouts (`build`), each checked to hold those archives' programs and packed
the same bytes on any machine, and the two packs must be the same bytes. The digest a
registry holds is checked against the image index that was packed.
"""

import gzip
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from typing import NamedTuple, NoReturn, TypedDict

from producer.archives import write_bytes
from producer.release import EPOCH_SECONDS, LICENCE_FILES, PROGRAM, ROOT, Release

CONTAINERFILE = ROOT / "packaging" / "image" / "Containerfile"
# The Linux targets the image is built for, by the architecture an OCI
# platform names: the archives of the static musl builds alone.
ARCHITECTURES = {"x86_64-unknown-linux-musl": "amd64"}
INDEX = "application/vnd.oci.image.index.v1+json"
MANIFEST = "application/vnd.oci.image.manifest.v1+json"
# Who the program runs as, and how it starts.
USER = "65532:65532"
ENTRYPOINT = [f"/{PROGRAM}"]
# Where the image holds the licence files, as each archive holds them.
DOCS = f"usr/share/doc/{PROGRAM}"
# The builder that builds the image: the pinned BuildKit in a container of Docker's. The
# builder of this name is the command's own: `fetch` removes it, whoever made it, and makes
# it again at each run, and `build` alone uses it. No builder of another name is taken or
# changed.
BUILDER = f"{PROGRAM}-image"
# How far apart, in seconds, the files of the two builds' contexts are dated.
DAY = 86_400


class Ran(NamedTuple):
    """How a command ended, and what it wrote to standard output."""

    code: int
    out: str


Docker = Callable[[Sequence[str], Mapping[str, str]], Ran]
"""Runs `docker` with the arguments given and these variables added to the environment."""


def found(program: str, use: str = "the image's build runs it") -> str:
    """The path of `program` on the `PATH`, refused where there is none, with `use`, what
    the program is run for."""
    path = shutil.which(program)
    if path is None:
        refuse(f"no `{program}` is on the `PATH`, and {use}")
    return path


def docker(arguments: Sequence[str], variables: Mapping[str, str]) -> Ran:
    """Runs `docker`, its standard error the caller's, and returns how it ended."""
    done = subprocess.run(
        [found("docker"), *arguments],
        env={**os.environ, **variables},
        check=False,
        stdout=subprocess.PIPE,
        text=True,
    )
    return Ran(done.returncode, done.stdout)


class Commit(NamedTuple):
    """The commit that an image is built from: its name, and its time in seconds."""

    revision: str
    seconds: int


def head(root: Path = ROOT) -> Commit:
    """The commit that the checkout at `root` stands at, which the image names, and whose
    time it takes for every file it writes."""
    arguments = ["log", "-1", "--format=%H %ct"]
    done = subprocess.run(
        [found("git"), *arguments], cwd=root, check=False, stdout=subprocess.PIPE, text=True
    )
    if done.returncode != 0:
        ended = f"`git {' '.join(arguments)}` ended with {done.returncode}"
        refuse(f"{ended}: the image names the commit of a checkout of git's")
    revision, seconds = done.stdout.split()
    return Commit(revision, int(seconds))


class Descriptor(TypedDict):
    """What names a blob: its digest and its size."""

    digest: str
    size: int


class Manifest(TypedDict):
    """What an image is made of: its configuration and its layers."""

    config: Descriptor
    layers: list[Descriptor]


def refuse(why: str) -> NoReturn:
    """Ends the run, and says why."""
    sys.exit(f"package.py: {why}.")


def blob(layout: Path, descriptor: Descriptor) -> bytes:
    """The blob that `descriptor` names in `layout`, refused unless its bytes
    are the digest and the size it states."""
    algorithm, _, digest = descriptor["digest"].partition(":")
    data = (layout / "blobs" / algorithm / digest).read_bytes()
    if (
        algorithm != "sha256"
        or hashlib.sha256(data).hexdigest() != digest
        or len(data) != descriptor["size"]
    ):
        refuse(
            f"the blob `{descriptor['digest']}` of `{layout}` "
            "is not the digest and size its descriptor states"
        )
    return data


def program_of(release: Release, archives: Path, target: str, file: str = PROGRAM) -> bytes:
    """The program, or the file `file`, that the archive of `target` in
    `archives` holds, byte for byte."""
    name = release.archive_name(target)
    path = archives / name
    if not path.is_file():
        refuse(f"`{path}` is missing, and the image holds the program of each Linux archive")
    member = f"{name.removesuffix('.tar.gz')}/{file}"
    with tarfile.open(path, "r:gz") as tar:
        try:
            found = tar.extractfile(member)
        except KeyError:
            found = None
        if found is None:
            refuse(f"`{path}` holds no `{member}`")
        return found.read()


def context(release: Release, archives: Path, out: Path) -> list[Path]:
    """Writes the build context into `out`: the Containerfile, and the program
    of each Linux archive in `archives` as `kinegraph-<architecture>`, the bytes
    the archive holds, and the first such archive's licence files."""
    if out.exists():
        shutil.rmtree(out)
    written = [out / "Containerfile"]
    write_bytes(written[0], CONTAINERFILE.read_bytes())
    for target, architecture in ARCHITECTURES.items():
        release.platform(target)
        path = out / f"{PROGRAM}-{architecture}"
        write_bytes(path, program_of(release, archives, target), 0o555)
        written.append(path)
    first = next(iter(ARCHITECTURES))
    for name in LICENCE_FILES:
        path = out / name
        write_bytes(path, program_of(release, archives, first, name))
        written.append(path)
    return written


def holds_program(layer: bytes, file: str = PROGRAM) -> bytes | None:
    """The program at the root of a layer, or the file `file`, gzipped or not,
    where it holds one."""
    data = gzip.decompress(layer) if layer[:2] == b"\x1f\x8b" else layer
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:") as tar:
        for member in tar.getmembers():
            if member.name.lstrip("./") == file and member.isfile():
                found = tar.extractfile(member)
                return found.read() if found else None
    return None


def image_index(layout: Path) -> bytes:
    """The one image index that the layout's `index.json` names, and its
    bytes."""
    top = json.loads((layout / "index.json").read_bytes())
    named = top.get("manifests", [])
    if len(named) != 1 or named[0].get("mediaType") != INDEX:
        refuse(f"`{layout}/index.json` names {len(named)} manifests, and it names one image index")
    return blob(layout, named[0])


def checked(release: Release, layout: Path, archives: Path) -> bytes:
    """Holds the layout to the image the release states: one index of
    the platforms of `ARCHITECTURES` alone, each manifest's config running the
    program as the user and entrypoint stated, one of its layers holding
    at `/kinegraph` the program of that platform's archive in `archives`, byte for
    byte, and one holding each of that archive's licence files under `/usr/share/doc/kinegraph/`.
    Returns the index's bytes."""
    data = image_index(layout)
    index = json.loads(data)
    platforms: dict[str, Manifest] = {}
    for descriptor in index.get("manifests", []):
        platform = descriptor.get("platform", {})
        if descriptor.get("mediaType") != MANIFEST or platform.get("os") != "linux":
            refuse(f"the image index names `{descriptor.get('digest')}`, which is no Linux image")
        if platform.get("architecture") in platforms:
            refuse(f"the image index names two images for {platform.get('architecture')}")
        platforms[platform.get("architecture")] = json.loads(blob(layout, descriptor))
    if sorted(platforms) != sorted(ARCHITECTURES.values()):
        refuse(
            f"the image index holds the platforms {sorted(platforms)}, "
            f"and it holds {sorted(ARCHITECTURES.values())} alone"
        )
    for target, architecture in ARCHITECTURES.items():
        manifest = platforms[architecture]
        config = json.loads(blob(layout, manifest["config"])).get("config", {})
        if config.get("User") != USER or config.get("Entrypoint") != ENTRYPOINT:
            refuse(
                f"the {architecture} image runs as `{config.get('User')}` "
                f"from `{config.get('Entrypoint')}`, and it runs as `{USER}` from `{ENTRYPOINT}`"
            )
        held = [
            found
            for layer in manifest["layers"]
            if (found := holds_program(blob(layout, layer))) is not None
        ]
        if held != [program_of(release, archives, target)]:
            refuse(
                f"the {architecture} image does not hold the program of "
                f"`{release.archive_name(target)}` at `/{PROGRAM}`, once"
            )
        for name in LICENCE_FILES:
            docs = [
                found
                for layer in manifest["layers"]
                if (found := holds_program(blob(layout, layer), f"{DOCS}/{name}")) is not None
            ]
            if docs != [program_of(release, archives, target, name)]:
                refuse(
                    f"the {architecture} image does not hold the `{name}` of "
                    f"`{release.archive_name(target)}` at `/{DOCS}/{name}`, once"
                )
    return data


def pack(release: Release, layout: Path, archives: Path, out: Path) -> list[Path]:
    """Checks the layout `layout` (`checked`), then writes it as
    `kinegraph-<version>-image.oci.tar`, its entries sorted, each with a fixed
    time and no owner, and the image index's own bytes as
    `kinegraph-<version>-image-index.json`, whose SHA-256 is the image's digest."""
    index = checked(release, layout, archives)
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for path in sorted(layout.rglob("*")):
            name = path.relative_to(layout).as_posix()
            info = tarfile.TarInfo(name)
            info.mtime, info.uname, info.gname = EPOCH_SECONDS, "", ""
            if path.is_dir():
                info.type, info.mode = tarfile.DIRTYPE, 0o755
                tar.addfile(info)
            else:
                data = path.read_bytes()
                info.size, info.mode = len(data), 0o644
                tar.addfile(info, io.BytesIO(data))
    archive = out / release.image_archive()
    write_bytes(archive, buffer.getvalue())
    named = out / release.image_index()
    write_bytes(named, index)
    return [archive, named]


def pushed(index: Path, held: bytes) -> str:
    """The digest of the image index at `index`, refused unless `held`, what
    the registry gives back for the image pushed, is those same bytes."""
    data = index.read_bytes()
    wanted = f"sha256:{hashlib.sha256(data).hexdigest()}"
    found = f"sha256:{hashlib.sha256(held).hexdigest()}"
    if found != wanted:
        refuse(
            f"the registry holds `{found}` for the image pushed, and the one packed is `{wanted}`"
        )
    return wanted


def ran(run: Docker, arguments: list[str], variables: Mapping[str, str] | None = None) -> str:
    """What `docker` with `arguments` wrote, refused unless it ended well."""
    done = run(arguments, variables or {})
    if done.code != 0:
        refuse(f"`docker {' '.join(arguments)}` ended with {done.code}")
    return done.out


def platforms() -> str:
    """The platforms that the image is built for, as `docker buildx` names them."""
    return ",".join(f"linux/{architecture}" for architecture in ARCHITECTURES.values())


def fetch(release: Release, run: Docker) -> None:
    """Fetches what a build asks a registry for, and nothing else: the builder, made again
    from the pinned BuildKit, and the pinned base of each platform, which the builder then
    holds. Safe to run again after a failure, as a builder of an earlier try is removed."""
    if run(["buildx", "inspect", BUILDER], {}).code == 0:
        ran(run, ["buildx", "rm", BUILDER])
    buildkit = f"image={release.image['buildkit']}"
    create = ["buildx", "create", "--name", BUILDER, "--driver", "docker-container"]
    ran(run, [*create, "--driver-opt", buildkit, "--bootstrap"])
    with tempfile.TemporaryDirectory() as folder:
        base = Path(folder) / "Containerfile"
        base.write_text(f"FROM {release.image['base']}\n")
        output = ["--output", "type=oci,dest=/dev/null"]
        pull = ["buildx", "build", "--builder", BUILDER, "--platform", platforms(), *output]
        ran(run, [*pull, "--file", str(base), folder])


def ready(release: Release, run: Docker) -> None:
    """Refuses unless `docker buildx` is the pinned version, and the builder that `fetch`
    makes stands, with the pinned BuildKit."""
    buildx = release.image["buildx"]
    said = ran(run, ["buildx", "version"])
    if f" v{buildx} " not in said:
        refuse(f"`docker buildx version` says `{said.strip()}`, and the image is built by {buildx}")
    found = run(["buildx", "inspect", BUILDER], {})
    if found.code != 0:
        refuse(f"no builder `{BUILDER}` stands: run `package.py image-fetch` first")
    if f'image="{release.image["buildkit"]}"' not in found.out:
        refuse(f"the builder `{BUILDER}` does not run the pinned BuildKit: run `image-fetch` again")


def build(
    release: Release, archives: Path, out: Path, *, commit: Commit, run: Docker
) -> list[Path]:
    """Builds the image of the Linux archives in `archives` twice, with no cache, each from
    a context of its own whose files are dated a day after the other's, so that nothing of
    the first is in the second and a file's own time that is left in the image is seen;
    checks and packs each (`pack`), and refuses unless both packs are the same bytes. Writes
    the first into `out`, and asks no registry: `fetch` has asked it."""
    ready(release, run)
    labels = {
        "BASE": release.image["base"],
        "SOURCE": release.repository,
        "VERSION": release.version,
        "REVISION": commit.revision,
    }
    arguments = [f"--build-arg={name}={value}" for name, value in labels.items()]
    # `BUILDKIT_MULTI_PLATFORM` has it write an index for one platform too.
    once = ["--no-cache", "--build-arg=BUILDKIT_MULTI_PLATFORM=1", "--provenance=false"]
    once += ["--sbom=false", *arguments]
    # Every file that the build writes takes the commit's time: BuildKit rewrites no
    # earlier time, so each file of a context is dated one day or two after the commit.
    variables = {"SOURCE_DATE_EPOCH": str(commit.seconds)}
    packs: list[list[Path]] = []
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder)
        for n in (1, 2):
            written = work / f"context-{n}"
            context(release, archives, written)
            dated = commit.seconds + n * DAY
            for path in [written, *written.rglob("*")]:
                os.utime(path, (dated, dated))
            layout = work / f"layout-{n}"
            to = f"type=oci,tar=false,dest={layout},rewrite-timestamp=true"
            where = ["--file", str(written / "Containerfile"), "--output", to, str(written)]
            built = ["buildx", "build", "--builder", BUILDER, "--platform", platforms()]
            ran(run, [*built, *once, *where], variables)
            packs.append(pack(release, layout, archives, out if n == 1 else work / "image-2"))
        first, second = packs
        for one, other in zip(first, second, strict=True):
            if one.read_bytes() != other.read_bytes():
                refuse(f"the two builds of `{one.name}` are not the same bytes")
    return first
