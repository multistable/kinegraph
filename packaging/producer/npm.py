# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# 671a23c3ec720c92c389a290ec361e584e57cd76, by The munus Authors: its
# `npm_package` and its manifests of a platform's package and of the package
# that chooses, without the bills of materials, and under no scope.
"""The program on npm, under no scope: one package for each platform, `<npm-program>-<npm>`,
holding that platform's program, and the package that chooses among them, `<npm-program>`,
which depends on each, optionally, and runs the one that npm installed for the platform it
runs on, as esbuild ships.
"""

import json
from pathlib import Path

from producer.archives import tar_gz
from producer.release import LICENCE_FILES, PROGRAM, ROOT, Platform, Release, licence_files

LAUNCHER = ROOT / "packaging" / "npm" / f"{PROGRAM}.js"
# The program's place in a platform's package, which the launcher requires.
BINARY = f"bin/{PROGRAM}"
SCRIPT = f"bin/{PROGRAM}.js"

Manifest = dict[str, object]


def manifest(release: Release, platform: str | None, extra: Manifest) -> Manifest:
    """The manifest of the program's package for `platform`, or of the package that chooses
    where there is none, at the program's version, with `extra`."""
    return {
        "name": release.npm_name(platform),
        "version": release.version,
        "description": release.description,
        "license": release.licence,
        "repository": {"type": "git", "url": f"git+{release.repository}.git"},
        "publishConfig": {"access": "public"},
    } | extra


def platform_manifest(release: Release, platform: Platform) -> Manifest:
    """A platform's package: the program, which npm installs on that platform alone, by `os`
    and `cpu`."""
    system, cpu = platform["npm"].split("-")
    files = [BINARY, *LICENCE_FILES]
    extra: Manifest = {"os": [system], "cpu": [cpu], "files": files, "preferUnplugged": True}
    return manifest(release, platform["npm"], extra)


def chooser_manifest(release: Release) -> Manifest:
    """The package that chooses: each platform's package as an optional dependency at the
    program's version, and the launcher as the command `kinegraph`."""
    optional = {release.npm_name(p["npm"]): release.version for p in release.platforms}
    extra: Manifest = {
        "bin": {PROGRAM: SCRIPT},
        "files": [SCRIPT, *LICENCE_FILES],
        "optionalDependencies": optional,
    }
    return manifest(release, None, extra)


def package(
    release: Release, held: Manifest, program: tuple[str, bytes, int]
) -> list[tuple[str, bytes, int]]:
    """What a package holds: its manifest, the readme, the licence files with the notices, and
    the one program or the launcher."""
    files = [("package.json", (json.dumps(held, indent=2) + "\n").encode(), 0o644)]
    files += [("README.md", release.readme.encode(), 0o644)]
    files += [(name, data, 0o644) for name, data in licence_files(release)]
    return [*files, program]


def platform_package(release: Release, platform: Platform, binary: bytes, out: Path) -> Path:
    """The platform's package, `<npm-program>-<npm>`, holding the program byte for byte."""
    held = platform_manifest(release, platform)
    files = package(release, held, (BINARY, binary, 0o755))
    return tar_gz(out / release.npm_file(platform["npm"]), "package", files)


def chooser(release: Release, out: Path) -> Path:
    """The package that chooses, `<npm-program>`, holding the launcher."""
    held = chooser_manifest(release)
    files = package(release, held, (SCRIPT, LAUNCHER.read_bytes(), 0o755))
    return tar_gz(out / release.npm_file(), "package", files)
