# SPDX-License-Identifier: Apache-2.0
# After https://github.com/multistable/munus at
# 671a23c3ec720c92c389a290ec361e584e57cd76, by The munus Authors: its
# `producer/client.py`, without its second build and its bill, and with a
# dependency, which munus's client has none of. The TypeScript client is ours.
"""The two clients, the Python package `python/kinegraph` and the TypeScript package
`typescript/kinegraph`, each packed at the program's version, and the check of the image
of the action that uploads the Python client to PyPI.

hatchling writes the Python client's source distribution, and its wheel from that source
distribution, once. Each is held to the one list of what it may hold and to the metadata
that its `pyproject.toml` states. The TypeScript client is the JavaScript and the
declarations that the compiler emits from its source, packed as npm reads a package. The
action's image is read by skopeo, and held to the digest that `release.toml` holds.
"""

import hashlib
import json
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path
from typing import NotRequired, TypedDict

from producer.archives import tar_gz, write_bytes
from producer.image import found
from producer.release import EPOCH_SECONDS, ROOT, Release

PYTHON = ROOT / "python" / "kinegraph"
# The licence files each client holds: the project's own. A client bundles
# nothing of another's, so it holds no third-party notices.
LICENCES = ("LICENSE", "NOTICE")
# The modules that the TypeScript client exports, each as `./<name>`.
EXPORTS = ("describe",)


# The fields of `[project]` that the clients take.
Project = TypedDict(
    "Project",
    {
        "description": str,
        "license": str,
        "requires-python": str,
        "dependencies": list[str],
        "optional-dependencies": NotRequired[dict[str, list[str]]],
    },
)


def project_of() -> Project:
    """The `[project]` table of `python/kinegraph/pyproject.toml`."""
    text = (PYTHON / "pyproject.toml").read_text(encoding="utf-8")
    return tomllib.loads(text)["project"]


def extras() -> dict[str, list[str]]:
    """The extras that `python/kinegraph` states, each with its dependencies as written."""
    return dict(project_of().get("optional-dependencies", {}))


def dependencies() -> list[str]:
    """The dependencies that `python/kinegraph` states, each as it is written, and each of an
    extra as hatchling writes it in the metadata, with the extra's marker."""
    marked = [f"{d}; extra == {name!r}" for name, listed in extras().items() for d in listed]
    return [*project_of()["dependencies"], *marked]


def q(value: object) -> str:
    """A value as TOML reads it: JSON writes strings and lists alike."""
    return json.dumps(value)


def client_project(release: Release) -> str:
    """The `pyproject.toml` that hatchling builds the Python client from: its name,
    description, licence, Python, dependencies and extras as `python/kinegraph` states them, at
    the program's version, with the description as its readme."""
    project = project_of()
    return "\n".join(
        [
            "[build-system]",
            'requires = ["hatchling"]',
            'build-backend = "hatchling.build"',
            "[project]",
            f"name = {q(release.client_project)}",
            f"version = {q(release.python_version)}",
            f"description = {q(project['description'])}",
            f"readme = {{ text = {q(project['description'])}, content-type = 'text/plain' }}",
            f"license = {q(project['license'])}",
            f"license-files = {q(list(LICENCES))}",
            f"requires-python = {q(project['requires-python'])}",
            f"dependencies = {q(project['dependencies'])}",
            "optional-dependencies = { "
            + ", ".join(f"{q(name)} = {q(listed)}" for name, listed in extras().items())
            + " }",
            f"urls = {{ Source = {q(release.repository)} }}",
            "[tool.hatch.build.targets.wheel]",
            'packages = ["src/kinegraph"]',
            "[tool.hatch.build.targets.sdist]",
            'include = ["src/kinegraph", "LICENSE", "NOTICE"]',
            "",
        ]
    )


def modules() -> list[tuple[str, bytes]]:
    """Each file of the package `kinegraph`, by its path under `src/`, sorted: its modules and
    its marker of types."""
    source = PYTHON / "src"
    found = [
        path
        for path in sorted((source / "kinegraph").rglob("*"))
        if path.is_file() and (path.suffix == ".py" or path.name == "py.typed")
    ]
    return [(path.relative_to(source).as_posix(), path.read_bytes()) for path in found]


def hatchling(kind: str, project: Path, out: Path) -> Path:
    """One build of `kind`, `sdist` or `wheel`, by hatchling from `project` into `out`, with
    `SOURCE_DATE_EPOCH` fixed. hatchling is the one installed beside the interpreter that
    runs this, from `wheel/build.txt`; nothing is fetched."""
    build = (
        "import sys\nfrom hatchling.build import build_"
        + kind
        + "\nprint(build_"
        + kind
        + "(sys.argv[1]))"
    )
    environment = {"PATH": "/usr/bin:/bin", "SOURCE_DATE_EPOCH": str(EPOCH_SECONDS)}
    out.mkdir(parents=True, exist_ok=True)
    done = subprocess.run(
        [sys.executable, "-I", "-c", build, str(out.resolve())],
        cwd=project,
        env=environment,
        check=False,
        capture_output=True,
        text=True,
    )
    if done.returncode != 0:
        sys.exit(f"package.py: hatchling did not write the client's {kind}: {done.stderr.strip()}")
    return out / done.stdout.strip().splitlines()[-1]


def python_client(release: Release, out: Path) -> list[Path]:
    """The Python client's source distribution, and its wheel built from that source
    distribution, each checked (`client_problems`)."""
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        project = root / "project"
        write_bytes(project / "pyproject.toml", client_project(release).encode())
        for name, data in modules():
            write_bytes(project / "src" / name, data)
        for name in LICENCES:
            write_bytes(project / name, (ROOT / name).read_bytes())
        sdist = hatchling("sdist", project, out)
        with tarfile.open(sdist, "r:gz") as tar:
            tar.extractall(root / "unpacked", filter="data")
        unpacked = next((root / "unpacked").iterdir())
        wheel = hatchling("wheel", unpacked, out)
    problems = client_problems(release, wheel, sdist)
    for problem in problems:
        print(f"package.py: {problem}")
    if problems:
        sys.exit(1)
    return [wheel, sdist]


def metadata_problems(text: str, release: Release, where: str) -> list[str]:
    """What is wrong with the client's core metadata, `where` in its file: the project at the
    version, its Python, its dependencies and its extras, as `python/kinegraph` states them."""
    head = text.split("\n\n", 1)[0].splitlines()
    fields = [tuple(line.split(": ", 1)) for line in head if ": " in line]
    project = project_of()
    wanted = [
        ("Name", release.client_project),
        ("Version", release.python_version),
        ("Requires-Python", str(project["requires-python"])),
    ]
    problems = [
        f"{where} gives `{name}` as {[v for k, v in fields if k == name]}, and it is `{value}`"
        for name, value in wanted
        if [v for k, v in fields if k == name] != [value]
    ]
    requires = sorted(v for k, v in fields if k == "Requires-Dist")
    stated = sorted(dependencies())
    if requires != stated:
        problems.append(f"{where} requires {requires}, and `python/kinegraph` states {stated}")
    provides = sorted(v for k, v in fields if k == "Provides-Extra")
    named = sorted(extras())
    if provides != named:
        problems.append(f"{where} provides {provides}, and `python/kinegraph` states {named}")
    return problems


def client_problems(release: Release, wheel: Path, sdist: Path) -> list[str]:
    """What is wrong with the client's wheel and source distribution: a name that is not the
    release's, a file beside the package's own and its licence files, or metadata that is not
    the project's."""
    problems: list[str] = []
    named = release.client_files()[:2]
    if [wheel.name, sdist.name] != named:
        problems.append(f"the client is {[wheel.name, sdist.name]}, and it is {named}")
    stem = f"{release.client_project.replace('-', '_')}-{release.python_version}"
    info = f"{stem}.dist-info"
    allowed = {name for name, _ in modules()}
    allowed |= {f"{info}/{n}" for n in ("METADATA", "WHEEL", "RECORD")}
    allowed |= {f"{info}/licenses/{n}" for n in LICENCES}
    with zipfile.ZipFile(wheel) as archive:
        held = set(archive.namelist())
        problems += [
            f"`{wheel.name}` holds `{n}`, which it may not" for n in sorted(held - allowed)
        ]
        problems += [f"`{wheel.name}` lacks `{n}`" for n in sorted(allowed - held)]
        if f"{info}/METADATA" in held:
            text = archive.read(f"{info}/METADATA").decode()
            problems += metadata_problems(text, release, f"`{wheel.name}`")
    with tarfile.open(sdist, "r:gz") as tar:
        root = sdist.name.removesuffix(".tar.gz")
        names = {m.name.removeprefix(f"{root}/") for m in tar.getmembers() if m.isfile()}
        wanted = {f"src/{name}" for name, _ in modules()} | set(LICENCES)
        wanted |= {"pyproject.toml", "PKG-INFO"}
        problems += [
            f"`{sdist.name}` holds `{n}`, which it may not" for n in sorted(names - wanted)
        ]
        problems += [f"`{sdist.name}` lacks `{n}`" for n in sorted(wanted - names)]
        found = tar.extractfile(f"{root}/PKG-INFO") if "PKG-INFO" in names else None
        if found is not None:
            problems += metadata_problems(found.read().decode(), release, f"`{sdist.name}`")
    return problems


def typescript_manifest(release: Release) -> dict[str, object]:
    """The TypeScript client's `package.json`: its name at the program's version, and each
    module it exports, with its declarations."""
    exports = {
        f"./{name}": {"types": f"./{name}.d.ts", "default": f"./{name}.js"} for name in EXPORTS
    }
    return {
        "name": release.npm_client,
        "version": release.version,
        "description": project_of()["description"],
        "license": release.licence,
        "repository": {"type": "git", "url": f"git+{release.repository}.git"},
        "type": "module",
        "exports": exports,
    }


def typescript_client(release: Release, emitted: Path, out: Path) -> Path:
    """The TypeScript client's package, as npm reads one: a gzipped tar of `package/` that
    holds its manifest, its readme, the licence files, and the JavaScript and the
    declarations that the compiler emitted into `emitted` for each module it exports."""
    manifest = typescript_manifest(release)
    files = [("package.json", (json.dumps(manifest, indent=2) + "\n").encode(), 0o644)]
    files += [("README.md", f"{manifest['description']}\n".encode(), 0o644)]
    files += [(name, (ROOT / name).read_bytes(), 0o644) for name in LICENCES]
    for name in EXPORTS:
        for suffix in (".js", ".d.ts"):
            path = emitted / f"{name}{suffix}"
            if not path.is_file():
                sys.exit(f"package.py: `{path}` is missing, and the client exports `./{name}`.")
            files.append((path.name, path.read_bytes(), 0o644))
    return tar_gz(out / release.client_files()[2], "package", files)


def pypi_action_checked(release: Release, skopeo: str = "skopeo") -> str:
    """The digest of the image of the action that uploads to PyPI, as `skopeo inspect --raw`
    reads its manifest, tried three times, refused unless it is the digest that
    `release.toml` holds. A skopeo that fails is refused for itself, and so is one that
    writes nothing: no image was read, and nothing is said of its digest. So is a skopeo that
    is not on the `PATH`."""
    image, held = release.pypi_action["image"], release.pypi_action["digest"]
    reads = found(skopeo, "`pypi-action check` reads the action's image with it")
    command = [reads, "inspect", "--retry-times", "3", "--raw", f"docker://{image}"]
    read = subprocess.run(command, check=False, stdout=subprocess.PIPE)
    if read.returncode != 0:
        sys.exit(
            f"package.py: `skopeo inspect` of `{image}` ended with {read.returncode}; "
            "its lines above say why."
        )
    manifest = read.stdout
    if not manifest:
        sys.exit(
            f"package.py: `skopeo inspect --raw` wrote nothing, where it writes the manifest "
            f"of `{image}`: the image was not read."
        )
    digest = f"sha256:{hashlib.sha256(manifest).hexdigest()}"
    if digest != held:
        sys.exit(
            f"package.py: the image `{image}` is `{digest}`, and `packaging/release.toml` "
            f"holds `{held}`: read the action's release before taking the new digest."
        )
    return digest
