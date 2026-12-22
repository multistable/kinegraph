# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors. Where a
# case there leaves one platform of two out, it adds one here.
"""The image's own cases, which `package.py check` runs among the producer's.

The context holds each Linux archive's program; a layout that holds those
programs is packed the same bytes twice, the second with the clock a day on;
one that holds other bytes, another platform, or another user or entrypoint,
is refused; and the index a registry gives back passes only as the same bytes.
The fetch and the build are run against a stand-in for Docker, which records
what each is asked and writes the layout that a build would.
"""

import hashlib
import io
import json
import os
import re
import tarfile
import tempfile
import time
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from unittest import mock

from producer.archives import gzip_bytes, tar_gz
from producer.image import (
    ARCHITECTURES,
    BUILDER,
    DAY,
    DOCS,
    ENTRYPOINT,
    INDEX,
    MANIFEST,
    USER,
    Commit,
    Ran,
    build,
    context,
    fetch,
    found,
    head,
    pack,
    pushed,
)
from producer.release import LICENCE_FILES, NOTICES, PROGRAM, Release

# The licence files that each archive of the cases holds.
LICENCES = {name: f"the {name} of the cases".encode() for name in LICENCE_FILES}


def layer(files: list[tuple[str, bytes]]) -> bytes:
    """A gzipped layer of `files`, as a build writes one."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, data in files:
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), 0o555
            tar.addfile(info, io.BytesIO(data))
    return gzip_bytes(buffer.getvalue())


def stored(
    layout: Path, data: bytes, media: str, platform: dict[str, str] | None = None
) -> dict[str, object]:
    """Writes `data` as a blob of `layout`, and returns its descriptor."""
    digest = hashlib.sha256(data).hexdigest()
    path = layout / "blobs" / "sha256" / digest
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    descriptor: dict[str, object] = {
        "mediaType": media,
        "digest": f"sha256:{digest}",
        "size": len(data),
    }
    if platform:
        descriptor["platform"] = platform
    return descriptor


def laid_out(
    layout: Path,
    programs: dict[str, bytes],
    runs: dict[str, object] | None = None,
    *,
    again: bool = False,
    docs: dict[str, bytes] = LICENCES,
) -> None:
    """An OCI layout as `docker buildx` writes one, by hand: an index of one
    manifest for each architecture of `programs`, each on a base layer and a
    layer holding its program at `/kinegraph`, run as the image states unless
    `runs` gives another user or entrypoint, and the licence files `docs` under
    `/usr/share/doc/kinegraph/`. With `again`, the index names the first manifest twice."""
    base = stored(
        layout,
        layer([("etc/passwd", b"nonroot:x:65532:65532::/home/nonroot:/sbin/nologin\n")]),
        "application/vnd.oci.image.layer.v1.tar+gzip",
    )
    manifests: list[dict[str, object]] = []
    for architecture, program in programs.items():
        config = {
            "architecture": architecture,
            "os": "linux",
            "config": {"User": USER, "Entrypoint": ENTRYPOINT, **(runs or {})},
        }
        written = stored(
            layout, json.dumps(config).encode(), "application/vnd.oci.image.config.v1+json"
        )
        own = stored(
            layout,
            layer([(PROGRAM, program), *((f"{DOCS}/{n}", d) for n, d in docs.items())]),
            "application/vnd.oci.image.layer.v1.tar+gzip",
        )
        manifest = {
            "schemaVersion": 2,
            "mediaType": MANIFEST,
            "config": written,
            "layers": [base, own],
        }
        manifests.append(
            stored(
                layout,
                json.dumps(manifest).encode(),
                MANIFEST,
                {"architecture": architecture, "os": "linux"},
            )
        )
    manifests += manifests[:1] if again else []
    index = stored(
        layout,
        json.dumps({"schemaVersion": 2, "mediaType": INDEX, "manifests": manifests}).encode(),
        INDEX,
    )
    (layout / "index.json").write_text(json.dumps({"schemaVersion": 2, "manifests": [index]}))
    (layout / "oci-layout").write_text('{"imageLayoutVersion":"1.0.0"}')


def refused(run: Callable[[], object], words: str) -> bool:
    """Whether `run` exits with a refusal that holds `words`."""
    try:
        run()
    except SystemExit as stop:
        return words in str(stop.code)
    return False


def image_cases(release: Release) -> list[tuple[str, bool]]:
    """The image's cases, each a name and whether it passed."""
    results: list[tuple[str, bool]] = []
    programs = {
        architecture: f"\x7fELF {architecture}".encode() for architecture in ARCHITECTURES.values()
    }
    results.append(
        (
            "the image's base and its BuildKit are each named by a digest",
            all(
                re.fullmatch(r"[^@\s]+@sha256:[0-9a-f]{64}", release.image[name])
                for name in ("base", "buildkit")
            ),
        )
    )
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        archives = root / "archives"
        for target, architecture in ARCHITECTURES.items():
            stem = release.archive_name(target).removesuffix(".tar.gz")
            tar_gz(
                archives / release.archive_name(target),
                stem,
                [
                    (PROGRAM, programs[architecture], 0o755),
                    *((n, d, 0o644) for n, d in LICENCES.items()),
                ],
            )
        written = context(release, archives, root / "context")
        held = {path.name: path.read_bytes() for path in written}
        results.append(
            (
                "the image's context holds each Linux archive's program and licence files",
                all(held[f"{PROGRAM}-{a}"] == p for a, p in programs.items())
                and all(held[n] == d for n, d in LICENCES.items()),
            )
        )
        laid_out(root / "good", programs)
        first = pack(release, root / "good", archives, root / "packed-1")
        # The second pack a day later by the clock, as a run's two builds are
        # apart: a packer that stamped the time it runs would differ.
        later = time.time() + 86_400
        with (
            mock.patch("time.time", return_value=later),
            mock.patch("time.time_ns", return_value=int(later * 1e9)),
        ):
            second = pack(release, root / "good", archives, root / "packed-2")
        results.append(
            (
                "a layout of each archive's program is packed the same twice, a day apart",
                [p.read_bytes() for p in first] == [p.read_bytes() for p in second],
            )
        )
        index = first[1].read_bytes()
        results.append(
            (
                "the image's index is the blob its layout names, its SHA-256 the image's digest",
                hashlib.sha256(index).hexdigest()
                in {p.name for p in (root / "good" / "blobs" / "sha256").iterdir()},
            )
        )
        results.extend(refusals(release, programs, archives, first[1]))
        results.extend(builds(release, programs, archives))
    return results


def refusals(
    release: Release, programs: dict[str, bytes], archives: Path, packed: Path
) -> list[tuple[str, bool]]:
    """The cases of a layout that is refused, and of the index that a registry gives back."""
    results: list[tuple[str, bool]] = []
    index = packed.read_bytes()
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        laid_out(root / "other", {**programs, "amd64": b"\x7fELF built elsewhere"})
        results.append(
            (
                "a layout whose program is not its archive's is refused",
                refused(
                    lambda: pack(release, root / "other", archives, root / "o"),
                    "does not hold the program",
                ),
            )
        )
        laid_out(root / "more", {**programs, "riscv64": b"\x7fELF riscv64"})
        results.append(
            (
                "a layout that holds a platform beyond the archives' is refused",
                refused(
                    lambda: pack(release, root / "more", archives, root / "m"),
                    "the image index holds the platforms",
                ),
            )
        )
        without = {n: d for n, d in LICENCES.items() if n != NOTICES}
        laid_out(root / "bare", programs, docs=without)
        results.append(
            (
                "a layout that lacks the notices is refused",
                refused(
                    lambda: pack(release, root / "bare", archives, root / "b"),
                    f"does not hold the `{NOTICES}`",
                ),
            )
        )
        laid_out(root / "twice", programs, again=True)
        results.append(
            (
                "a layout that names two images for one platform is refused",
                refused(
                    lambda: pack(release, root / "twice", archives, root / "t"),
                    "two images for amd64",
                ),
            )
        )
        laid_out(root / "root", programs, {"User": "0:0"})
        results.append(
            (
                "a layout that runs as another user than 65532 is refused",
                refused(
                    lambda: pack(release, root / "root", archives, root / "r"), "runs as `0:0`"
                ),
            )
        )
        laid_out(root / "shell", programs, {"Entrypoint": ["/bin/sh"]})
        results.append(
            (
                "a layout that starts from another entrypoint than `/kinegraph` is refused",
                refused(
                    lambda: pack(release, root / "shell", archives, root / "s"),
                    "from `['/bin/sh']`",
                ),
            )
        )
        results.append(
            (
                "the index a registry gives back passes as the same bytes",
                pushed(packed, index) == f"sha256:{hashlib.sha256(index).hexdigest()}",
            )
        )
        results.append(
            (
                "an index a registry gives back of other bytes is refused",
                refused(lambda: pushed(packed, index + b"\n"), "the registry holds"),
            )
        )
    return results


class StandIn:
    """Docker, as the fetch and the build meet it: it records each command, and the text of
    the file that each build is given; says it is the `buildx` of `buildx`; holds a builder
    of the BuildKit `buildkit` once one is made; ends with 1 each command that `failing`
    names by its first two words; and writes for a build the layout of `programs`, run as
    `runs` gives for each build in turn."""

    def __init__(self, release: Release, programs: dict[str, bytes], *, made: bool) -> None:
        """A Docker that holds the builder where `made` says so, and has asked nothing yet."""
        self.release, self.programs, self.made = release, programs, made
        self.buildx, self.buildkit = release.image["buildx"], release.image["buildkit"]
        self.failing: list[str] = []
        self.files: list[str] = []
        self.asked: list[tuple[list[str], dict[str, str]]] = []
        self.runs: list[dict[str, object]] = []
        self.dated: list[float] = []

    def __call__(self, arguments: Sequence[str], variables: Mapping[str, str]) -> Ran:
        """Answers one command."""
        given = list(arguments)
        self.asked.append((given, dict(variables)))
        if " ".join(given[:2]) in self.failing:
            return Ran(1, "")
        if "--file" in given:
            self.files.append(Path(given[given.index("--file") + 1]).read_text())
        if given[:2] == ["buildx", "version"]:
            return Ran(0, f"github.com/docker/buildx v{self.buildx} abc\n")
        if given[:2] == ["buildx", "inspect"]:
            driver = f'Driver Options: image="{self.buildkit}"\n'
            return Ran(0, driver) if self.made else Ran(1, "")
        if given[:2] == ["buildx", "create"]:
            self.made = True
        output = next((a for a in given if a.startswith("type=oci,tar=false,dest=")), None)
        if output is not None:
            layout = Path(output.split(",")[2].removeprefix("dest="))
            self.dated.append((Path(given[-1]) / "Containerfile").stat().st_mtime)
            laid_out(layout, self.programs, self.runs.pop(0) if self.runs else None)
        return Ran(0, "")


def asked_for(release: Release, commit: Commit, given: list[str]) -> list[str]:
    """What a build of `commit` asks `docker` for, whole, from the context and the layout
    that `given` names: the pinned builder and base, each label with its value, the platforms
    of the archives, no cache, provenance or bill of materials, and an index written as a
    layout whose times are rewritten to the commit's."""
    context = given[-1]
    output = next(a for a in given if a.startswith("type=oci,tar=false,dest="))
    layout = output.split(",")[2].removeprefix("dest=")
    platforms = ",".join(f"linux/{architecture}" for architecture in ARCHITECTURES.values())
    return [
        *["buildx", "build", "--builder", BUILDER, "--platform", platforms, "--no-cache"],
        *["--build-arg=BUILDKIT_MULTI_PLATFORM=1", "--provenance=false", "--sbom=false"],
        f"--build-arg=BASE={release.image['base']}",
        f"--build-arg=SOURCE={release.repository}",
        f"--build-arg=VERSION={release.version}",
        f"--build-arg=REVISION={commit.revision}",
        *["--file", f"{context}/Containerfile"],
        *["--output", f"type=oci,tar=false,dest={layout},rewrite-timestamp=true", context],
    ]


def fetches(release: Release, programs: dict[str, bytes]) -> list[tuple[str, bool]]:
    """The cases of the fetch, of a program that the command does not find, and of a
    folder where git finds no commit."""
    results: list[tuple[str, bool]] = []
    fresh = StandIn(release, programs, made=False)
    fetch(release, fresh)
    asked = [given for given, _ in fresh.asked]
    platforms = ",".join(f"linux/{architecture}" for architecture in ARCHITECTURES.values())
    results.append(
        (
            "the fetch makes the builder of the pinned BuildKit, and pulls the pinned base",
            asked[1][:3] == ["buildx", "create", "--name"]
            and f"image={release.image['buildkit']}" in asked[1]
            and asked[2][:6] == ["buildx", "build", "--builder", BUILDER, "--platform", platforms]
            and "type=oci,dest=/dev/null" in asked[2]
            and fresh.files == [f"FROM {release.image['base']}\n"],
        )
    )
    unmade = StandIn(release, programs, made=False)
    unmade.failing = ["buildx create"]
    results.append(
        (
            "a fetch whose builder cannot be made is refused",
            refused(lambda: fetch(release, unmade), "ended with 1"),
        )
    )
    results.append(
        (
            "a program that is not on the `PATH` is refused",
            refused(lambda: found("kinegraph-no-such-program"), "is on the `PATH`"),
        )
    )
    # Git looks for a checkout in each folder upward, so it is told to stop above this one.
    with tempfile.TemporaryDirectory() as folder:
        above = {"GIT_CEILING_DIRECTORIES": str(Path(folder).resolve().parent)}
        with mock.patch.dict(os.environ, above):
            results.append(
                (
                    "a folder that is no checkout of git's is refused",
                    refused(lambda: head(Path(folder)), "ended with 128"),
                )
            )
    again = StandIn(release, programs, made=True)
    fetch(release, again)
    results.append(
        (
            "a fetch run again removes the builder of the try before it",
            [given[:2] for given, _ in again.asked][:3]
            == [["buildx", "inspect"], ["buildx", "rm"], ["buildx", "create"]],
        )
    )
    return results


def builds(release: Release, programs: dict[str, bytes], archives: Path) -> list[tuple[str, bool]]:
    """The cases of the build that the fetch readies."""
    results = fetches(release, programs)
    commit = Commit("c0ffee", 1_700_000_000)
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        built = StandIn(release, programs, made=True)
        written = build(release, archives, root / "out", commit=commit, run=built)
        both = [(given, variables) for given, variables in built.asked if "--no-cache" in given]
        results.append(
            (
                "the build builds twice with no cache, named by the commit and dated by its time",
                [path.name for path in written] == [release.image_archive(), release.image_index()]
                and [variables for _, variables in both]
                == [{"SOURCE_DATE_EPOCH": str(commit.seconds)}] * 2
                and all(f"--build-arg=REVISION={commit.revision}" in given for given, _ in both),
            )
        )
        results.append(
            (
                "each build asks for the image as stated, every argument with its value",
                all(given == asked_for(release, commit, given) for given, _ in both),
            )
        )
        results.append(
            (
                "the two builds' contexts are dated a day apart, both later than the commit",
                built.dated == [commit.seconds + DAY, commit.seconds + 2 * DAY],
            )
        )
        other = StandIn(release, programs, made=True)
        other.buildx = "0.0.1"
        results.append(
            (
                "a build by another `buildx` than the pinned one is refused",
                refused(
                    lambda: build(release, archives, root / "o", commit=commit, run=other),
                    "the image is built by",
                ),
            )
        )
        stale = StandIn(release, programs, made=True)
        stale.buildkit = "mirror.gcr.io/moby/buildkit:v0.1.0"
        results.append(
            (
                "a builder of another BuildKit than the pinned one is refused",
                refused(
                    lambda: build(release, archives, root / "k", commit=commit, run=stale),
                    "does not run the pinned BuildKit",
                ),
            )
        )
        none = StandIn(release, programs, made=False)
        results.append(
            (
                "a build with no builder that the fetch made is refused",
                refused(
                    lambda: build(release, archives, root / "n", commit=commit, run=none),
                    "run `package.py image-fetch` first",
                ),
            )
        )
        apart = StandIn(release, programs, made=True)
        apart.runs = [{}, {"Env": ["BUILT=second"]}]
        results.append(
            (
                "a build whose two images are not the same bytes is refused",
                refused(
                    lambda: build(release, archives, root / "a", commit=commit, run=apart),
                    "are not the same bytes",
                ),
            )
        )
    return results
