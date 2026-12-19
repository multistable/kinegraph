# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at
# eb1d956e0904efbd6d0225760ed756fecdb49b23, by The munus Authors, without what
# only a release reads: the crates, the bundles of each bill with what it
# describes, the client's bill of materials, the notices as a file of their own,
# and the attestations.
"""What `release.toml` and the workspace state, read once.

That is the release's paths, names and versions, and the project that hatchling builds a
platform's wheel from.
"""

import json
import re
import sys
import tomllib
from pathlib import Path
from typing import TypedDict

ROOT = Path(__file__).resolve().parent.parent.parent
RELEASE = ROOT / "packaging" / "release.toml"
WHEEL_HOOK = ROOT / "packaging" / "wheel" / "hatch_build.py"
PROGRAM = "kinegraph"
PROGRAM_CRATE = ROOT / "crates" / "hosts" / PROGRAM
# The licence files that each archive, wheel and image holds: the project's own,
# and the notices of what the program is built from, which the job `program`
# writes with cargo-about (`packaging/notices/`) and `platform` takes as `--notices`.
NOTICES = "THIRD-PARTY-NOTICES"
LICENCE_FILES = ("LICENSE", "NOTICE", NOTICES)
# A fixed time for every entry of a zip or a tar, so that a rebuild is the
# same file: the earliest a zip can hold.
EPOCH = (1980, 1, 1, 0, 0, 0)
EPOCH_SECONDS = 315532800


# The forms a release's version takes, which every registry reads alike:
# `X.Y.Z`, or a pre-release `X.Y.Z-alpha.N`, `X.Y.Z-beta.N` or `X.Y.Z-rc.N`;
# never build metadata (`+…`). PyPI spells a pre-release `X.Y.ZaN`, `X.Y.ZbN`,
# `X.Y.ZrcN`, which orders as SemVer does.
VERSION = re.compile(
    r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-(alpha|beta|rc)\.(0|[1-9][0-9]*))?"
)
PYTHON_PRE = {"alpha": "a", "beta": "b", "rc": "rc"}


def python_spelling(version: str) -> str:
    """The version as PyPI spells it: `1.2.3` stays, `1.2.3-rc.1` is `1.2.3rc1`.
    Refuses any other form."""
    found = VERSION.fullmatch(version)
    if found is None:
        sys.exit(
            f"package.py: the workspace's version `{version}` is not `X.Y.Z` or "
            "`X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`, the forms a release takes."
        )
    major, minor, patch, pre, number = found.groups()
    return f"{major}.{minor}.{patch}" + (f"{PYTHON_PRE[pre]}{number}" if pre else "")


def npm_tag(version: str) -> str:
    """The dist-tag that npm takes `version` under: `latest` for `X.Y.Z`, and the
    pre-release's word for a pre-release, since npm takes no pre-release without a tag and
    `latest` is a release's alone."""
    found = VERSION.fullmatch(version)
    return (found.group(4) if found else None) or "latest"


class Platform(TypedDict):
    """A platform of `release.toml`: its Rust target, GitHub's runner, and its wheel's tags."""

    target: str
    runner: str
    npm: str
    wheel: list[str]


class Release:
    """What `release.toml` and the workspace state, read once."""

    def __init__(self) -> None:
        """Reads the three files."""
        release = tomllib.loads(RELEASE.read_text(encoding="utf-8"))
        workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        crate = tomllib.loads((PROGRAM_CRATE / "Cargo.toml").read_text(encoding="utf-8"))
        self.project: str = release["pypi-project"]
        self.client_project: str = release["pypi-client-project"]
        self.npm_client: str = release["npm-client"]
        self.npm_program: str = release["npm-program"]
        self.pypi_action: dict[str, str] = release["pypi-action"]
        self.platforms: list[Platform] = release["platform"]
        self.python: str = release["python"]
        self.client_python: str = release["client-python"]
        # The image's base and the BuildKit that builds it, each by its
        # digest.
        self.image: dict[str, str] = release["image"]
        # The version of cargo-about that writes the notices.
        self.cargo_about: str = release["cargo-about"]
        # The version of cargo-cyclonedx that writes the bills of materials.
        self.cargo_cyclonedx: str = release["cargo-cyclonedx"]
        # The notices, when a command that packs is given them.
        self.notices: bytes | None = None
        self.version: str = workspace["workspace"]["package"]["version"]
        self.python_version: str = python_spelling(self.version)
        self.licence: str = workspace["workspace"]["package"]["license"]
        self.repository: str = workspace["workspace"]["package"]["repository"]
        self.description: str = crate["package"]["description"]
        self.readme: str = (PROGRAM_CRATE / "README.md").read_text(encoding="utf-8")

    def archive_name(self, target: str) -> str:
        """The name of a target's archive."""
        return f"{PROGRAM}-{self.version}-{target}.tar.gz"

    def wheel_name(self, platform: Platform) -> str:
        """The name of a platform's wheel."""
        name = self.project.replace("-", "_")
        return f"{name}-{self.python_version}-py3-none-{'.'.join(platform['wheel'])}.whl"

    def npm_name(self, platform: str | None = None) -> str:
        """The name on npm of the program's package for `platform` (a platform's `npm`),
        `<npm-program>-<platform>`; with no platform, of the package that chooses."""
        return f"{self.npm_program}-{platform}" if platform else self.npm_program

    def npm_file(self, platform: str | None = None) -> str:
        """The file of `npm_name(platform)`, named as `npm pack` names an unscoped package."""
        return f"{self.npm_name(platform)}-{self.version}.tgz"

    def npm_tag(self) -> str:
        """The dist-tag that npm takes this version under (`npm_tag`)."""
        return npm_tag(self.version)

    def client_files(self) -> list[str]:
        """The names of the Python client's wheel and source distribution, and of the
        TypeScript client's package."""
        name = self.client_project.replace("-", "_")
        return [
            f"{name}-{self.python_version}-py3-none-any.whl",
            f"{name}-{self.python_version}.tar.gz",
            f"{self.npm_client}-{self.version}.tgz",
        ]

    def image_archive(self) -> str:
        """The image's OCI layout, as one tar."""
        return f"{PROGRAM}-{self.version}-image.oci.tar"

    def image_index(self) -> str:
        """The image's index, whose SHA-256 is the image's digest."""
        return f"{PROGRAM}-{self.version}-image-index.json"

    def platform(self, target: str) -> Platform:
        """The platform of `target`, refused where the release has none."""
        for platform in self.platforms:
            if platform["target"] == target:
                return platform
        sys.exit(f"package.py: `{target}` is no target of `{RELEASE.relative_to(ROOT)}`.")

    def metadata(self) -> str:
        """The name and version that every wheel's `METADATA` carries, as
        hatchling reads them from the project `wheel_project` writes."""
        project = tomllib.loads(wheel_project(self, self.platforms[0]))["project"]
        return f"Name: {project['name']}\nVersion: {project['version']}\n"


def licence_files(release: Release) -> list[tuple[str, bytes]]:
    """The licence files' names and bytes; the notices are the ones given."""
    if release.notices is None:
        sys.exit(
            f"package.py: give the notices with `--notices`, "
            f"the `{NOTICES}` that the job `program` writes."
        )
    return [
        (name, release.notices if name == NOTICES else (ROOT / name).read_bytes())
        for name in LICENCE_FILES
    ]


def wheel_project(release: Release, platform: Platform) -> str:
    """The `pyproject.toml` from which hatchling writes a platform's wheel:
    the release's names and version, core metadata 2.4, and the hook with the
    program and the tag. Strings are written as JSON writes them, which TOML
    reads alike."""
    q = json.dumps
    tag = f"py3-none-{'.'.join(platform['wheel'])}"
    return "\n".join(
        [
            "[build-system]",
            f"requires = [{q('hatchling')}]",
            f"build-backend = {q('hatchling.build')}",
            "",
            "[project]",
            f"name = {q(release.project)}",
            f"version = {q(release.python_version)}",
            f"description = {q(release.description)}",
            f"readme = {{ file = {q('README.md')}, content-type = {q('text/markdown')} }}",
            f"license = {q(release.licence)}",
            f"license-files = [{', '.join(q(name) for name in LICENCE_FILES)}]",
            "",
            "[project.urls]",
            f"Repository = {q(release.repository)}",
            "",
            "[tool.hatch.build.targets.wheel]",
            "bypass-selection = true",
            f"core-metadata-version = {q('2.4')}",
            "",
            "[tool.hatch.build.targets.wheel.hooks.custom]",
            f"path = {q(WHEEL_HOOK.name)}",
            f"program = {q(PROGRAM)}",
            f"tag = {q(tag)}",
            "",
        ]
    )
