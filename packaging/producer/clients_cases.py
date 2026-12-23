# SPDX-License-Identifier: Apache-2.0
"""The cases of the two clients: the Python client held to the one list of what it may hold
and to the metadata that `python/kinegraph` states, the TypeScript client's package, and the
list of what PyPI takes.

They run with no hatchling and no compiler installed: the files are laid out by hand, as
hatchling and the compiler lay them out.
"""

import copy
import hashlib
import tarfile
import tempfile
from pathlib import Path

from producer.archives import tar_gz, write_bytes, write_zip
from producer.clients import (
    EXPORTS,
    LICENCES,
    client_problems,
    dependencies,
    modules,
    project_of,
    pypi_action_checked,
    typescript_client,
)
from producer.image_cases import refused
from producer.release import Release
from producer.sums import pypi_files

Cases = list[tuple[str, bool]]


def metadata(release: Release, other: dict[str, str]) -> bytes:
    """Core metadata as hatchling writes it, with each field of `other` given its value there;
    `Requires-Dist` there stands for every dependency."""
    project = project_of()
    other = dict(other)
    depends = other.pop("Requires-Dist", None)
    listed = [depends] if depends is not None else dependencies()
    fields = {
        "Name": release.client_project,
        "Version": release.python_version,
        "Requires-Python": project["requires-python"],
    } | other
    lines = [
        "Metadata-Version: 2.4",
        *(f"{name}: {value}" for name, value in fields.items()),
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


def pypi_action_cases(release: Release) -> Cases:
    """The cases of `pypi-action check`, each with a manifest whose digest `release.toml`
    is made to hold, or not."""
    manifest = b'{"schemaVersion": 2}'
    held = copy.copy(release)
    held.pypi_action = release.pypi_action | {
        "digest": f"sha256:{hashlib.sha256(manifest).hexdigest()}"
    }
    return [
        (
            "the PyPI action's image whose digest `release.toml` holds passes",
            pypi_action_checked(held, manifest) == held.pypi_action["digest"],
        ),
        (
            "the PyPI action's image of another digest is refused, saying to read its release",
            refused(
                lambda: pypi_action_checked(held, manifest + b"\n"),
                "read the action's release before taking the new digest",
            ),
        ),
        (
            "no manifest of the PyPI action's image is refused, as the image not read",
            refused(lambda: pypi_action_checked(held, b""), "the image was not read"),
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
