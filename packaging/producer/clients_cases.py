# SPDX-License-Identifier: Apache-2.0
"""The cases of the two clients: the Python client held to the one list of what it may hold
and to the metadata that `python/kinegraph` states, the TypeScript client's package, and the
list of what PyPI takes.

They run with no hatchling and no compiler installed: the files are laid out by hand, as
hatchling and the compiler lay them out.
"""

import copy
import hashlib
import os
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from pathlib import Path

from producer.archives import tar_gz, write_bytes, write_zip
from producer.clients import (
    EXPORTS,
    LICENCES,
    client_problems,
    client_project,
    dependencies,
    extras,
    modules,
    project_of,
    pypi_action_checked,
    typescript_client,
)
from producer.image_cases import refused
from producer.release import ROOT, Release
from producer.sums import pypi_files

Cases = list[tuple[str, bool]]


def metadata(release: Release, other: dict[str, str]) -> bytes:
    """Core metadata as hatchling writes it, with each field of `other` given its value there;
    `Requires-Dist` there stands for every dependency, and `Provides-Extra` for every extra."""
    project = project_of()
    other = dict(other)
    depends = other.pop("Requires-Dist", None)
    listed = [depends] if depends is not None else dependencies()
    provided = other.pop("Provides-Extra", None)
    named = [provided] if provided is not None else list(extras())
    fields = {
        "Name": release.client_project,
        "Version": release.python_version,
        "Requires-Python": project["requires-python"],
    } | other
    lines = [
        "Metadata-Version: 2.4",
        *(f"{name}: {value}" for name, value in fields.items()),
        *(f"Provides-Extra: {n}" for n in named),
        *(f"Requires-Dist: {d}" for d in listed),
    ]
    return ("\n".join(lines) + "\n\nThe description.\n").encode()


def laid_out(
    release: Release,
    out: Path,
    *,
    extra: tuple[str, str] = ("", ""),
    other: dict[str, str] | None = None,
    into: str = "wheel",
) -> tuple[Path, Path]:
    """The client's wheel and source distribution as hatchling lays them out, with the files
    of `extra`, one beside the wheel's package and one beside the source's, and the fields of
    `other` in the metadata of one file alone: the wheel's, or with `into` the source's."""
    wheel_name, sdist_name = release.client_files()[:2]
    info = f"{wheel_name.split('-py3')[0]}.dist-info"
    held = metadata(release, (other or {}) if into == "wheel" else {})
    source_held = metadata(release, (other or {}) if into == "source" else {})
    files = [(name, data, 0o644) for name, data in modules()]
    files += [(f"{info}/{n}", held, 0o644) for n in ("METADATA",)]
    files += [(f"{info}/{n}", b"x\n", 0o644) for n in ("WHEEL", "RECORD")]
    files += [(f"{info}/licenses/{n}", b"x\n", 0o644) for n in LICENCES]
    if extra[0]:
        files.append((extra[0], b"x\n", 0o644))
    wheel = write_zip(out / wheel_name, files)
    source = [(f"src/{name}", data, 0o644) for name, data in modules()]
    source += [(n, b"x\n", 0o644) for n in (*LICENCES, "pyproject.toml")]
    source.append(("PKG-INFO", source_held, 0o644))
    if extra[1]:
        source.append((extra[1], b"x\n", 0o644))
    sdist = tar_gz(out / sdist_name, sdist_name.removesuffix(".tar.gz"), source)
    return wheel, sdist


def python_cases(release: Release, root: Path) -> Cases:
    """The cases of the Python client's wheel and source distribution."""
    good = laid_out(release, root / "good")
    extra = laid_out(release, root / "extra", extra=("kinegraph/secret.py", ""))
    source = laid_out(release, root / "source", extra=("", "setup.py"))

    def refused(field: str, value: str, into: str = "wheel") -> bool:
        """Whether metadata whose `field` is `value`, in the wheel or the source alone, is
        refused, by its value and by the name of that file."""
        files = laid_out(release, root / f"{field}-{into}", other={field: value}, into=into)
        named = files[0 if into == "wheel" else 1].name
        found = client_problems(release, *files)
        return any(value in problem and f"`{named}`" in problem for problem in found)

    return [
        (
            "the Python client as hatchling lays it out passes",
            client_problems(release, *good) == [],
        ),
        (
            "a Python client that holds a file beside its package's own is refused",
            "kinegraph/secret.py" in " ".join(client_problems(release, *extra)),
        ),
        (
            "a Python client that requires what `python/kinegraph` does not state is refused",
            refused("Requires-Dist", "pydantic>=1"),
        ),
        (
            "a Python client that lacks an extra that `python/kinegraph` states is refused",
            refused("Provides-Extra", "other"),
        ),
        (
            "a Python client that requires no extra's marked dependency is refused",
            refused("Requires-Dist", "pydantic>=2.14.4"),
        ),
        (
            "the Python client's project states each extra that `python/kinegraph` states",
            tomllib.loads(client_project(release))["project"].get("optional-dependencies")
            == extras(),
        ),
        (
            "an extra's dependency is required with the extra's marker, as hatchling writes it",
            "temporalio>=1.38.0; extra == 'temporal'" in dependencies(),
        ),
        (
            "a source distribution that holds a file beyond its list is refused",
            "setup.py" in " ".join(client_problems(release, *source)),
        ),
        (
            "a Python client whose metadata names another project is refused",
            refused("Name", "other-project"),
        ),
        ("a Python client at another version is refused", refused("Version", "9.9.9")),
        (
            "a source distribution whose metadata is at another version is refused",
            refused("Version", "9.9.9", into="source"),
        ),
        (
            "a Python client that states another lowest Python is refused",
            refused("Requires-Python", ">=3.99"),
        ),
    ]


def typescript_cases(release: Release, root: Path) -> Cases:
    """The cases of the TypeScript client's package."""
    emitted = root / "emitted"
    for name in EXPORTS:
        write_bytes(emitted / f"{name}.js", b"export {};\n")
        write_bytes(emitted / f"{name}.d.ts", b"export type Context = string;\n")
    packed = typescript_client(release, emitted, root / "out")
    with tarfile.open(packed, "r:gz") as tar:
        names = sorted(member.name for member in tar.getmembers())
        found = tar.extractfile("package/package.json")
        manifest = found.read().decode() if found else ""
    wanted = sorted(
        f"package/{n}"
        for n in (
            "package.json",
            "README.md",
            *LICENCES,
            *(f"{e}{s}" for e in EXPORTS for s in (".js", ".d.ts")),
        )
    )
    (emitted / f"{EXPORTS[0]}.d.ts").unlink()
    try:
        typescript_client(release, emitted, root / "again")
        refused = False
    except SystemExit:
        refused = True
    return [
        (
            "the TypeScript client holds its manifest, readme, licences, code and types alone",
            names == wanted,
        ),
        (
            "the TypeScript client is at the version, with the types of each module it exports",
            f'"version": "{release.version}"' in manifest
            and all(f'"types": "./{e}.d.ts"' in manifest for e in EXPORTS),
        ),
        ("a TypeScript client whose declarations were not emitted is refused", refused),
    ]


# A `skopeo` that writes its arguments into `asked` beside it, then the file `manifest`
# beside it, where there is one, and ends with what `code` holds.
PLANTED_SKOPEO = """#!/bin/sh
here=$(dirname "$0")
printf '%s\\n' "$@" > "$here/asked"
[ -f "$here/manifest" ] && cat "$here/manifest"
code=$(cat "$here/code")
[ "$code" = 0 ] || echo "planted: unauthorized" >&2
exit "$code"
"""


PATH = os.environ.get("PATH", "")


def checked_by_command(root: Path, read: bytes | None, code: int, path: str) -> tuple[int, str]:
    """How `package.py pypi-action check` ends, and what it says on standard error, with
    `path` as the `PATH`, the skopeo planted in `root` having written `read`, or nothing
    where it is none, and ended with `code`."""
    (root / "manifest").unlink(missing_ok=True)
    if read is not None:
        (root / "manifest").write_bytes(read)
    (root / "code").write_text(str(code), encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-I", str(ROOT / "packaging" / "package.py"), "pypi-action", "check"],
        cwd=root,
        env={**os.environ, "PATH": path},
        check=False,
        capture_output=True,
        text=True,
    )
    return ran.returncode, ran.stderr


def pypi_action_cases(release: Release) -> Cases:
    """The cases of `pypi-action check`, with a planted `skopeo`: the command as the release
    runs it, which holds the real digest, so each of its runs is a refusal; and the image
    that passes, through the function, with `release.toml` made to hold its digest."""
    manifest = b'{"schemaVersion": 2}'
    held = copy.copy(release)
    held.pypi_action = release.pypi_action | {
        "digest": f"sha256:{hashlib.sha256(manifest).hexdigest()}"
    }
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        skopeo = root / "skopeo"
        skopeo.write_text(PLANTED_SKOPEO, encoding="utf-8")
        skopeo.chmod(0o755)

        def checked(read: bytes | None, *, code: int = 0, path: str = "") -> tuple[int, str]:
            """`checked_by_command` in this folder, the planted skopeo first on the `PATH`
            unless `path` is given."""
            return checked_by_command(root, read, code, path or f"{root}{os.pathsep}{PATH}")

        (root / "manifest").write_bytes(manifest)
        (root / "code").write_text("0", encoding="utf-8")
        passed = pypi_action_checked(held, str(skopeo)) == held.pypi_action["digest"]
        (root / "manifest").write_bytes(manifest + b"\n")
        off = refused(
            lambda: pypi_action_checked(held, str(skopeo)),
            "read the action's release before taking the new digest",
        )
        (root / "none").mkdir()
        missing = checked(manifest, path=str(root / "none"))
        empty = checked(None)
        other = checked(manifest)
        failed = checked(manifest, code=1)
        asked = (root / "asked").read_text(encoding="utf-8")
    image = release.pypi_action["image"]
    return [
        ("the PyPI action's image whose digest `release.toml` holds passes", passed),
        (
            "the PyPI action's image of another digest is refused, saying to read its release",
            other[0] == 1 and "read the action's release before taking the new digest" in other[1],
        ),
        (
            "a skopeo that writes nothing is refused, as the image not read",
            empty[0] == 1 and "the image was not read" in empty[1],
        ),
        (
            "a skopeo that ends in failure is refused for itself, with how it ended",
            failed[0] == 1 and "`skopeo inspect`" in failed[1] and "ended with 1" in failed[1],
        ),
        (
            "skopeo's own lines stand above the refusal of a skopeo that fails",
            "planted: unauthorized" in failed[1]
            and failed[1].index("planted: unauthorized") < failed[1].index("ended with 1"),
        ),
        ("a manifest one byte off the held digest is refused", off),
        (
            "no skopeo on the `PATH` is refused by a line that says what reads with it",
            missing[0] == 1
            and "no `skopeo` is on the `PATH`, and `pypi-action check` reads" in missing[1]
            and "Traceback" not in missing[1],
        ),
        (
            "skopeo is asked for the manifest of the action's image, by its tag, three times",
            asked == f"inspect\n--retry-times\n3\n--raw\ndocker://{image}\n",
        ),
    ]


def clients_cases(release: Release) -> Cases:
    """The cases of the two clients, and of the list of what PyPI takes."""
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        results = python_cases(release, root / "python")
        results += typescript_cases(release, root / "typescript")
    results += pypi_action_cases(release)
    taken = pypi_files(release)
    wheels = [name for name in taken if name.endswith(".whl")]
    results.append(
        (
            "PyPI takes a wheel for each platform and the client's, and the client's source alone",
            len(wheels) == len(release.platforms) + 1
            and [n for n in taken if n not in wheels] == [release.client_files()[1]],
        )
    )
    return results
