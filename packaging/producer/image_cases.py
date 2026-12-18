# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors. Where a
# case there leaves one platform of two out, it adds one here.
"""The image's own cases, which `package.py check` runs among the producer's.

The context holds each Linux archive's program; a layout that holds those
programs is packed the same bytes twice, the second with the clock a day on;
one that holds other bytes, another platform, or another user or entrypoint,
is refused; and the index a registry gives back passes only as the same bytes.
"""

import hashlib
import io
import json
import re
import tarfile
import tempfile
import time
from collections.abc import Callable
from pathlib import Path
from unittest import mock

from producer.archives import gzip_bytes, tar_gz
from producer.image import (
    ARCHITECTURES,
    DOCS,
    ENTRYPOINT,
    INDEX,
    MANIFEST,
    USER,
    context,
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
