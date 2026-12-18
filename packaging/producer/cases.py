# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors, without the
# cases of what a release alone reads.
"""The producer's own cases, which `package.py check` runs."""

import gzip
import hashlib
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import warnings
import zlib
from collections.abc import Callable
from pathlib import Path

from producer.archives import Entry, archive, tar_gz, write_zip
from producer.bills import Bill, bill_crates, cut, differ, linked_crates, named_crates
from producer.binaries import meets_tags, stand_in_binary
from producer.image_cases import image_cases
from producer.release import (
    NOTICES,
    PROGRAM,
    ROOT,
    Platform,
    Release,
    licence_files,
    python_spelling,
)
from producer.sums import files, unsummed
from producer.wheels import Build, pypi_accepts, record_line, wheel, wheel_problems

Cases = list[tuple[str, bool]]
"""Each case by its name, and whether it passed."""


def self_check(release: Release) -> None:
    """The producer's own cases: the list of what a wheel may hold refuses each
    fault planted in a good wheel, PyPI's tag rule passes and refuses its cases,
    and a binary is held to its wheel's tags. Prints one line a case; exits
    non-zero when one fails."""
    platform = release.platforms[0]
    program = b"\x7fprogram"
    release.notices = b"THIRD-PARTY NOTICES\n\n- serde 1.0.0\n"
    stem = f"{release.project.replace('-', '_')}-{release.python_version}"
    info = f"{stem}.dist-info"
    script = f"{stem}.data/scripts/{PROGRAM}"
    tags = "".join(f"Tag: py3-none-{tag}\n" for tag in platform["wheel"])
    # A wheel laid out by hand as hatchling lays it out, for the cases: they
    # run with no hatchling installed.
    files = [
        (script, program, 0o755),
        (f"{info}/METADATA", f"Metadata-Version: 2.4\n{release.metadata()}".encode(), 0o644),
    ]
    files += [
        (f"{info}/WHEEL", f"Wheel-Version: 1.0\nRoot-Is-Purelib: false\n{tags}".encode(), 0o644)
    ]
    files += [(f"{info}/licenses/{name}", data, 0o644) for name, data in licence_files(release)]
    files.append(
        (
            f"{info}/RECORD",
            "".join(f"{record_line(n, d)}\n" for n, d, _ in files).encode()
            + f"{info}/RECORD,,\n".encode(),
            0o644,
        )
    )
    results = built_twice(release, platform, program, files)
    results += fault_cases(release, platform, program, files)
    results += platform_cases(release, platform, program)
    results += archive_cases(release, program)
    results += notices_cases(release)
    results += sums_cases(release)
    results += cover_cases()
    results.extend(image_cases(release))
    results.extend(loading())
    for what, passed in results:
        print(("pass: " if passed else "FAIL: ") + what)
    if not all(passed for _, passed in results):
        sys.exit(1)


def built_twice(release: Release, platform: Platform, program: bytes, files: list[Entry]) -> Cases:
    """The cases of a wheel that is built twice, from `files` as hatchling lays them out."""
    results: Cases = []
    with tempfile.TemporaryDirectory() as folder:
        good = write_zip(Path(folder) / "good" / release.wheel_name(platform), files)

        def stand_in(*, differ: bool) -> Build:
            """A builder that writes the laid-out wheel, its second build one
            byte off the first when `differ`."""
            builds: list[Path] = []

            def build(release: Release, platform: Platform, _: bytes, out: Path) -> Path:
                builds.append(out)
                changed = [
                    (
                        n,
                        d + b"\n" if differ and len(builds) > 1 and n.endswith("/METADATA") else d,
                        m,
                    )
                    for n, d, m in files
                ]
                return write_zip(out / release.wheel_name(platform), changed)

            return build

        twice = wheel(release, platform, program, Path(folder) / "twice", stand_in(differ=False))
        results.append(
            (
                "a wheel whose two builds are the same bytes is written",
                twice.read_bytes() == good.read_bytes(),
            )
        )
        try:
            wheel(release, platform, program, Path(folder) / "apart", stand_in(differ=True))
            apart = False
        except SystemExit as stop:
            apart = "two builds of" in str(stop.code)
        results.append(("a wheel whose second build differs by one byte is refused", apart))
    return results


def fault_cases(release: Release, platform: Platform, program: bytes, files: list[Entry]) -> Cases:
    """The cases of a good wheel of `files`, and of each fault planted in it."""
    results: Cases = []
    script = files[0][0]
    with tempfile.TemporaryDirectory() as folder:
        good = write_zip(Path(folder) / "good" / release.wheel_name(platform), files)

        def planted(
            name: str,
            change: Callable[[list[Entry]], list[Entry]],
            words: str,
            binary: bytes | None = None,
        ) -> None:
            with warnings.catch_warnings():
                # zipfile warns of the planted duplicate, which is the point.
                warnings.simplefilter("ignore", UserWarning)
                path = write_zip(Path(folder) / name / good.name, change([*files]))
            found = wheel_problems(path, release, platform, binary)
            results.append(
                (
                    f"a wheel that {name.replace('-', ' ')} is refused",
                    any(words in p for p in found),
                )
            )

        results.append(
            (
                "the release's wheel holds what the list gives",
                wheel_problems(good, release, platform, program) == [],
            )
        )
        planted(
            "holds-one-more-file",
            lambda f: [*f[:-1], ("kinegraph/__init__.py", b"", 0o644), f[-1]],
            "which no wheel of the release may hold",
        )
        planted(
            "holds-a-file-of-pathspec",
            lambda f: [*f[:-1], ("pathspec/__init__.py", b"", 0o644), f[-1]],
            "`pathspec/__init__.py`, which no wheel",
        )
        planted(
            "holds-a-file-of-hatchling",
            lambda f: [*f[:-1], ("hatchling/build.py", b"", 0o644), f[-1]],
            "`hatchling/build.py`, which no wheel",
        )
        planted(
            "names-a-dependency",
            lambda f: [
                (n, d + b"Requires-Dist: pathspec\n", m) if n.endswith("/METADATA") else (n, d, m)
                for n, d, m in f
            ],
            "names a dependency",
        )
        planted("lacks-the-program", lambda f: f[1:], f"lacks `{script}`")
        planted(
            "lacks-the-notices",
            lambda f: [entry for entry in f if not entry[0].endswith(f"/{NOTICES}")],
            f"/licenses/{NOTICES}`",
        )
        planted(
            "holds-the-program-unexecutable",
            lambda f: [(f[0][0], f[0][1], 0o644), *f[1:]],
            "has mode 0o644",
        )
        planted(
            "holds-another-program-than-its-record",
            lambda f: [(f[0][0], b"other", 0o755), *f[1:]],
            "`RECORD`",
        )
        planted("holds-the-program-twice", lambda f: [f[0], *f], "twice")
        planted("is-made-from-another-binary", lambda f: f, "not the binary", b"another")
        planted(
            "gives-other-tags-in-wheel",
            lambda f: [
                (n, d.replace(b"Tag: py3-none-", b"Tag: py3-none-x"), m)
                if n.endswith("/WHEEL")
                else (n, d, m)
                for n, d, m in f
            ],
            "its `WHEEL` gives the tags",
        )
    return results


def platform_cases(release: Release, platform: Platform, program: bytes) -> Cases:
    """The cases of the tags that PyPI takes, and of a binary held to its wheel's."""
    results: Cases = []
    try:
        with tempfile.TemporaryDirectory() as folder:
            wheel(release, {**platform, "wheel": ["linux_x86_64"]}, program, Path(folder))
        refused = False
    except SystemExit as stop:
        refused = "PyPI refuses the platform tag `linux_x86_64`" in str(stop.code)
    results.append(("the producer refuses to write a wheel that the list refuses", refused))
    results.extend(
        (f"PyPI's rule accepts `{tag}`", pypi_accepts(tag))
        for tag in (
            "macosx_10_12_x86_64",
            "macosx_11_0_arm64",
            "manylinux_2_17_aarch64",
            "manylinux2014_x86_64",
            "musllinux_1_1_x86_64",
        )
    )
    results.extend(
        (f"PyPI's rule refuses `{tag}`", not pypi_accepts(tag))
        for tag in (
            "linux_x86_64",
            "macosx_11_5_arm64",
            "macosx_16_0_arm64",
            "musllinux_1_1_ppc64",
            "manylinux_2_17_riscv32",
        )
    )
    results.append(
        (
            "every platform of `release.toml` carries tags PyPI accepts",
            all(pypi_accepts(t) for p in release.platforms for t in p["wheel"]),
        )
    )

    def meets(platform: Platform, binary: bytes) -> str:
        try:
            meets_tags(platform, binary)
        except SystemExit as stop:
            return str(stop.code)
        return ""

    results.append(
        (
            "every platform of `release.toml` meets a stand-in binary of its target",
            all(meets(p, stand_in_binary(p["target"])) == "" for p in release.platforms),
        )
    )
    by_target = {p["target"]: p for p in release.platforms}
    linux = by_target.get("x86_64-unknown-linux-musl", release.platforms[-1])
    lying: Platform = {
        **linux,
        "wheel": [tag.replace("x86_64", "aarch64") for tag in linux["wheel"]],
    }
    results.append(
        (
            "an x86_64 binary's wheel tagged aarch64 is refused",
            "is for `aarch64`" in meets(lying, stand_in_binary(linux["target"])),
        )
    )
    mac = by_target.get("aarch64-apple-darwin", release.platforms[0])
    results.append(
        (
            "an arm64 macOS wheel tagged macosx_10_9 is refused",
            "promises 10.9"
            in meets({**mac, "wheel": ["macosx_10_9_arm64"]}, stand_in_binary(mac["target"])),
        )
    )
    results.append(
        (
            "a binary for another processor is refused",
            "is for `x86_64`" in meets(mac, stand_in_binary("x86_64-apple-darwin")),
        )
    )
    results.append(
        (
            "a Linux binary that loads a C library is refused",
            "loads a C library" in meets(linux, stand_in_binary(linux["target"], interpreter=True)),
        )
    )
    return results


def sums_cases(release: Release) -> Cases:
    """The cases of the check of a file against the run's `SHA256SUMS`."""
    results: Cases = []
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        built = root / files(release)[0]
        built.write_bytes(b"built")
        other = root / "other.whl"
        other.write_bytes(b"other")
        sums = root / "SHA256SUMS"
        sums.write_text(f"{hashlib.sha256(b'built').hexdigest()}  {built.name}\n")
        results.append(
            ("a file that `SHA256SUMS` names with its digest passes", unsummed(sums, [built]) == [])
        )
        results.append(
            (
                "a file that `SHA256SUMS` does not name is refused",
                "is not named" in " ".join(unsummed(sums, [other])),
            )
        )
        built.write_bytes(b"built again")
        results.append(
            (
                "a file whose bytes are not the ones `SHA256SUMS` names is refused",
                "names" in " ".join(unsummed(sums, [built])),
            )
        )
    results.append(
        (
            "a run makes an archive, a wheel and a bill of materials for each platform",
            len(files(release)) == 3 * len(release.platforms),
        )
    )
    return results


def cover_cases() -> Cases:
    """The cases of the notices and the bills held to the crates the program links."""
    linked = linked_crates("kinegraph v1.0.0 (/w)\nserde v1.0.0\nmemchr v2.7.0 (*)\n")
    named = named_crates("- kinegraph 1.0.0\n- serde 1.0.0\n- memchr 2.7.0\n")
    wide: Bill = {
        "components": [
            {"type": "library", "bom-ref": "serde", "name": "serde", "version": "1.0.0"},
            {"type": "library", "bom-ref": "memchr", "name": "memchr", "version": "2.7.0"},
            {"type": "library", "bom-ref": "h2", "name": "h2", "version": "0.4.20"},
        ],
        "dependencies": [
            {"ref": "kinegraph", "dependsOn": ["serde", "h2"]},
            {"ref": "serde", "dependsOn": ["memchr"]},
            {"ref": "h2", "dependsOn": ["memchr"]},
        ],
    }
    narrow = cut(json.loads(json.dumps(wide)), linked)
    program = linked - {"kinegraph 1.0.0"}
    return [
        (
            "cargo tree's lines are read as the crates linked",
            linked == {"kinegraph 1.0.0", "serde 1.0.0", "memchr 2.7.0"},
        ),
        ("notices that name exactly the crates linked pass", differ(named, linked) == ([], [])),
        (
            "notices that leave a linked crate out are refused, naming it",
            differ(named - {"memchr 2.7.0"}, linked) == (["memchr 2.7.0"], []),
        ),
        (
            "notices that name a crate the program does not link are refused, naming it",
            differ(named | {"windows-sys 0.61.2"}, linked) == ([], ["windows-sys 0.61.2"]),
        ),
        (
            "empty notices name no crate, and are refused",
            differ(named_crates(""), linked)[0] == sorted(linked),
        ),
        (
            "a program's bill is cut to the crates it links, each other's entry and mention out",
            bill_crates(narrow) == {"serde 1.0.0", "memchr 2.7.0"}
            and narrow.get("dependencies")
            == [
                {"ref": "kinegraph", "dependsOn": ["serde"]},
                {"ref": "serde", "dependsOn": ["memchr"]},
            ],
        ),
        (
            "a program's bill that names exactly what it links, but itself, passes",
            differ(bill_crates(narrow), program) == ([], []),
        ),
        (
            "a program's bill that names a crate the program does not link is refused",
            differ(bill_crates(wide), program) == ([], ["h2 0.4.20"]),
        ),
    ]


def notices_cases(release: Release) -> Cases:
    """The cases of cargo-about's configuration, held to the policy and to the release."""
    results: Cases = []
    about = tomllib.loads(
        (ROOT / "packaging" / "notices" / "about.toml").read_text(encoding="utf-8")
    )
    allow = tomllib.loads((ROOT / "deny.toml").read_text(encoding="utf-8"))["licenses"]["allow"]
    results.append(
        (
            "cargo-about accepts exactly the licences the policy admits",
            sorted(about["accepted"]) == sorted(allow),
        )
    )
    results.append(
        (
            (
                "cargo-about reads exactly the release's targets, "
                "so the notices name what the released binaries link"
            ),
            sorted(about["targets"]) == sorted(p["target"] for p in release.platforms),
        )
    )
    return results


def archive_cases(release: Release, program: bytes) -> Cases:
    """The cases of a version's spelling, of the licence files, and of an archive."""
    results: Cases = []
    by_target = {p["target"]: p for p in release.platforms}
    linux = by_target.get("x86_64-unknown-linux-musl", release.platforms[-1])
    try:
        python_spelling("0.1.0+build.1")
        results.append(("a version in no form of a release is refused", False))
    except SystemExit:
        results.append(("a version in no form of a release is refused", True))
    spelled = [
        python_spelling(version)
        for version in ("1.2.3", "1.2.3-alpha.1", "1.2.3-beta.1", "1.2.3-rc.1")
    ]
    results.append(
        (
            "PyPI's spelling of a version is `1.2.3`, `1.2.3a1`, `1.2.3b1` and `1.2.3rc1`",
            spelled == ["1.2.3", "1.2.3a1", "1.2.3b1", "1.2.3rc1"],
        )
    )
    results.append(
        (
            (
                "the licence files of each package are `LICENSE` and `NOTICE`, "
                "as they stand here, and the notices given"
            ),
            licence_files(release)
            == [(name, (ROOT / name).read_bytes()) for name in ("LICENSE", "NOTICE")]
            + [(NOTICES, release.notices or b"")],
        )
    )
    with tempfile.TemporaryDirectory() as folder:
        archived = archive(release, linux["target"], program, Path(folder))
        with tarfile.open(archived) as tar:
            in_archive = {
                Path(member.name).name: (file and file.read(), member.mode)
                for member in tar.getmembers()
                for file in [tar.extractfile(member)]
            }
    wanted = {
        PROGRAM: (program, 0o755),
        "README.md": (release.readme.encode(), 0o644),
        **{name: (data, 0o644) for name, data in licence_files(release)},
    }
    results.append(
        (
            "an archive holds the program, executable, its readme and its licences, byte for byte",
            in_archive == wanted,
        )
    )
    with tempfile.TemporaryDirectory() as folder:
        packed = tar_gz(
            Path(folder) / "a.tar.gz", "a", [("kinegraph", b"kinegraph", 0o755)]
        ).read_bytes()
    tar = gzip.decompress(packed)
    level6 = zlib.compressobj(6, zlib.DEFLATED, -15)
    results.append(
        (
            "an archive's gzip is the same header and level-6 deflate, whatever Python writes it",
            packed[:10] == bytes.fromhex("1f8b08000000000000ff")
            and packed[10:-8] == level6.compress(tar) + level6.flush(),
        )
    )
    return results


def loading() -> list[tuple[str, bool]]:
    """The case of the one way `package.py` loads a module: `own`, from the
    script's own folder; a module of the same name planted in the working
    directory, or on `PYTHONPATH`, is not the one loaded."""
    packaging = ROOT / "packaging"
    with tempfile.TemporaryDirectory() as folder:
        planted = Path(folder)
        (planted / "producer").mkdir()
        (planted / "producer" / "__init__.py").write_text("raise SystemExit('planted')\n")
        environment = {**os.environ, "PYTHONPATH": folder}
        ran = subprocess.run(
            [sys.executable, "-I", str(packaging / "package.py"), "runtime", "python"],
            cwd=folder,
            env=environment,
            check=False,
            capture_output=True,
            text=True,
        )
    case = "a module of the producer's name planted on `PYTHONPATH` or beside it is not loaded"
    return [(case, ran.returncode == 0 and ran.stdout == f"{Release().python}\n")]
