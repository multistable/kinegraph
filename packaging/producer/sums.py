# SPDX-License-Identifier: Apache-2.0
"""What the release run makes, and the check of each file against its `SHA256SUMS`.

Every artefact of a run passes from job to job through the run's own artefact store, and a job
that uploads or publishes a file checks it here first, against the `SHA256SUMS` that the job
`digests` wrote in the same run: the files it hands on are the files that were built, and attested.
"""

import hashlib
import json
import re
import sys
from pathlib import Path

from producer.bills import bill_name
from producer.release import Release, npm_tag


def matrix(release: Release, *, musl: bool = False) -> str:
    """The platforms as the JSON of a job's matrix: each target, the runner that runs its
    program and the one that builds it, its wheel's name and its npm package's file; with
    `musl`, the Linux targets alone."""
    rows = [
        {
            "target": p["target"],
            "runner": p["runner"],
            "builder": p.get("builder", p["runner"]),
            "wheel": release.wheel_name(p),
            "npm": release.npm_file(p["npm"]),
        }
        for p in release.platforms
        if not musl or p["target"].endswith("-linux-musl")
    ]
    return json.dumps({"include": rows})


def files(release: Release) -> list[str]:
    """The name of every artefact that a run makes, sorted: each platform's archive, wheel and
    bill of materials, the image's layout and index, the two clients, and the program's npm
    packages."""
    names = [release.archive_name(p["target"]) for p in release.platforms]
    names += [release.wheel_name(p) for p in release.platforms]
    names += [bill_name(release, p["target"]) for p in release.platforms]
    names += [release.image_archive(), release.image_index()]
    names += release.client_files()
    names += [release.npm_file(p["npm"]) for p in release.platforms]
    names.append(release.npm_file())
    return sorted(names)


def pypi_files(release: Release) -> list[str]:
    """The name of every file that PyPI takes, in the order of its upload: each platform's
    wheel, then the Python client's wheel and source distribution."""
    return [release.wheel_name(p) for p in release.platforms] + release.client_files()[:2]


def npm_files(release: Release) -> list[str]:
    """The name of every file that npm takes, in the order of its upload: each platform's
    package, then the package that chooses, which depends on them, then the TypeScript
    client."""
    platforms = [release.npm_file(p["npm"]) for p in release.platforms]
    return [*platforms, release.npm_file(), release.client_files()[2]]


# The statuses of `git ls-remote --exit-code`: it found the reference, or found none.
FOUND, NONE = 0, 2


def untagged(status: int) -> str:
    """The output that says whether the version is untagged, from the status of
    `git ls-remote --exit-code` for its tag: 0 found it, 2 found none, and any other
    status read nothing, which is refused."""
    if status not in (FOUND, NONE):
        sys.exit(f"`git ls-remote` ended with {status}: the tags cannot be read, run again.")
    return f"untagged={'true' if status == NONE else 'false'}"


def stable(version: str) -> str:
    """The output that says whether `version` is stable: a version with no pre-release
    part, which a push to `main` publishes, and the one that npm takes under `latest`."""
    return f"stable={'true' if npm_tag(version) == 'latest' else 'false'}"


def dev_tag(commit: str) -> str:
    """The tag of the development build of `commit`, a full commit id: `dev-<commit>`, outside
    `v*`, which the release's own tags and their rule hold, and one name for the image and the
    pre-release alike."""
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        sys.exit(f"package.py: `{commit}` is no full commit id, and a build is named by one.")
    return f"dev-{commit}"


def unsummed(sums: Path, paths: list[Path]) -> list[str]:
    """What is wrong with each of `paths` against `sums`: a file that it does not name, or names
    with another SHA-256."""
    named: dict[str, str] = {}
    for line in sums.read_text(encoding="utf-8").splitlines():
        digest, _, name = line.partition("  ")
        named[name] = digest
    problems: list[str] = []
    for path in paths:
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        if path.name not in named:
            problems.append(f"`{path.name}` is not named in `{sums.name}`")
        elif named[path.name] != digest:
            problems.append(
                f"`{path.name}` is {digest}, and `{sums.name}` names {named[path.name]}"
            )
    return problems
