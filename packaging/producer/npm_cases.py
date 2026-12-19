# SPDX-License-Identifier: Apache-2.0
"""The cases of the program on npm: what each platform's package and the package that
chooses hold, the names that the launcher finds them by, and the tag that npm takes a version
under."""

import json
import tarfile
import tempfile
from pathlib import Path

from producer.npm import BINARY, LAUNCHER, SCRIPT, chooser, platform_package
from producer.release import LICENCE_FILES, Release, npm_tag

Cases = list[tuple[str, bool]]
Held = dict[str, tuple[bytes, int]]


def held(path: Path) -> Held:
    """Each file of a package by its path under `package/`, with its bytes and mode."""
    found: Held = {}
    with tarfile.open(path, "r:gz") as tar:
        for member in tar.getmembers():
            data = tar.extractfile(member)
            found[member.name.removeprefix("package/")] = (
                data.read() if data else b"",
                member.mode,
            )
    return found


def npm_cases(release: Release) -> Cases:
    """The cases of the platforms' packages, the package that chooses, and the tag."""
    program = b"\x7fELF the program"
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder)
        platform = release.platforms[0]
        ours = held(platform_package(release, platform, program, out))
        chosen = held(chooser(release, out))
    listed = sorted(["package.json", "README.md", *LICENCE_FILES])
    manifest = json.loads(ours["package.json"][0])
    choosing = json.loads(chosen["package.json"][0])
    system, cpu = platform["npm"].split("-")
    optional = {f"{release.scope}/{p['npm']}": release.version for p in release.platforms}
    return [
        (
            "a platform's package holds its manifest, readme, licence files and the program alone",
            sorted(ours) == sorted([*listed, BINARY]),
        ),
        (
            "a platform's package holds the program byte for byte at `bin/kinegraph`, runnable",
            ours[BINARY] == (program, 0o755),
        ),
        (
            "a platform's package is `<scope>/<npm>` at the version, for its system and processor",
            manifest["name"] == f"{release.scope}/{platform['npm']}"
            and manifest["version"] == release.version
            and (manifest["os"], manifest["cpu"]) == ([system], [cpu]),
        ),
        (
            "the package that chooses holds its manifest, readme, licence files and the launcher",
            sorted(chosen) == sorted([*listed, SCRIPT])
            and chosen[SCRIPT][0] == LAUNCHER.read_bytes(),
        ),
        (
            "the package that chooses is `<scope>/<npm-chooser>`, the command `kinegraph`",
            choosing["name"] == f"{release.scope}/{release.chooser}"
            and choosing["bin"] == {"kinegraph": SCRIPT},
        ),
        (
            "the package that chooses depends on each platform's, optionally, at the version",
            choosing["optionalDependencies"] == optional and "dependencies" not in choosing,
        ),
        (
            "every npm package lists the licence and the notices among its files",
            manifest["files"] == [BINARY, *LICENCE_FILES]
            and choosing["files"] == [SCRIPT, *LICENCE_FILES],
        ),
        (
            "npm takes a pre-release under its word, and never under `latest`",
            [npm_tag(v) for v in ("1.2.3", "0.1.0-alpha.0", "1.0.0-beta.2", "2.0.0-rc.1")]
            == ["latest", "alpha", "beta", "rc"],
        ),
    ]
