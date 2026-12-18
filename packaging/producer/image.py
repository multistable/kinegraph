# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors. The image
# holds one platform today, the one that CI builds, and munus's holds two. An index
# that names two images for one platform is refused here, and not there.
"""The container image, from its build context to the digest that a registry holds.

The context is made from the Linux archives. The OCI layout that `docker buildx` writes is
checked to hold those archives' programs, and packed the same bytes on any machine. The digest
a registry holds is checked against the image index that was packed.
"""

import gzip
import hashlib
import io
import json
import shutil
import sys
import tarfile
from pathlib import Path
from typing import NoReturn, TypedDict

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
