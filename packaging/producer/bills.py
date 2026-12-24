# SPDX-License-Identifier: Apache-2.0
# From https://github.com/multistable/munus at 671a23c3ec720c92c389a290ec361e584e57cd76,
# by The munus Authors: `boms`, `linked`, `cut` and `notices_cover`, for the program's
# platforms alone, and without the second writing that made a bill the same bytes;
# `notices_cover` is here the hold of `notices` and `boms_cover`.
"""The bills of materials of the program, and its notices, each held to what it links."""

import json
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import TypedDict

from producer.release import PROGRAM, PROGRAM_CRATE, ROOT, Release

Component = TypedDict(
    "Component", {"type": str, "bom-ref": str, "name": str, "version": str}, total=False
)


class Dependency(TypedDict, total=False):
    """A component's entry of the dependencies: what it depends on, by reference."""

    ref: str
    dependsOn: list[str]


# The two fields of a name and its version, as `cargo tree` prints a crate.
FIELDS = 2


class Bill(TypedDict, total=False):
    """The parts of a CycloneDX bill of materials that the checks read."""

    components: list[Component]
    dependencies: list[Dependency]


def bill_name(release: Release, target: str) -> str:
    """The bill of the program on `target`, as a file of the release."""
    return f"{PROGRAM}-{release.version}-{target}.cdx.json"


def boms(release: Release, out: Path) -> list[Path]:
    """A CycloneDX bill of materials, from `cargo cyclonedx`, of the program on each
    platform, cut to what the build of that platform links.

    The tool reads one resolution of the whole workspace, whose features are those of
    every member at once, and writes one file into the folder of each member: so each
    bill is written without build dependencies, cut to `linked`, and the other files
    are removed."""
    out.mkdir(parents=True, exist_ok=True)
    written: list[Path] = []
    for platform in release.platforms:
        target = platform["target"]
        stem = f"bom-{target}"
        command = ["cargo", "cyclonedx", "--manifest-path", str(PROGRAM_CRATE / "Cargo.toml")]
        command += ["--format", "json", "--spec-version", "1.6", "--target", target]
        command += ["--override-filename", stem, "--no-build-deps"]
        subprocess.run(command, cwd=ROOT, check=True)
        bill = cut(json.loads((PROGRAM_CRATE / f"{stem}.json").read_text("utf-8")), linked(target))
        path = out / bill_name(release, target)
        path.write_text(json.dumps(bill, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        written.append(path)
        for left in (ROOT / "crates").rglob(f"{stem}.json"):
            left.unlink()
    return written


def linked(target: str, cargo: str = "cargo") -> set[str]:
    """The crates the program links on `target`, as `<name> <version>`: its normal
    dependencies as `cargo build -p kinegraph --target <target>` resolves them. A
    `cargo tree` that fails is refused, with how it ended."""
    command = [cargo, "tree", "--locked", "-p", PROGRAM, "-e", "normal", "--target", target]
    command += ["--prefix", "none", "-f", "{p}"]
    tree = subprocess.run(command, cwd=ROOT, check=False, stdout=subprocess.PIPE, text=True)
    if tree.returncode != 0:
        sys.exit(
            f"package.py: `cargo tree` of what the program links on {target} ended with "
            f"{tree.returncode}; its lines above say why."
        )
    return linked_crates(tree.stdout)


def cut(bill: Bill, links: set[str]) -> Bill:
    """A bill cut to the crates in `links`: each other component taken out, with its own
    entry of the dependencies and every mention of it in the others."""
    components = bill.get("components", [])
    kept = [component for component in components if crate(component) in links]
    gone = {c.get("bom-ref") for c in components} - {c.get("bom-ref") for c in kept}
    bill["components"] = kept
    if "dependencies" in bill:
        dependencies: list[Dependency] = []
        for entry in bill["dependencies"]:
            if entry.get("ref") in gone:
                continue
            kept_entry = Dependency(**entry)
            if "dependsOn" in entry:
                kept_entry["dependsOn"] = [r for r in entry["dependsOn"] if r not in gone]
            dependencies.append(kept_entry)
        bill["dependencies"] = dependencies
    return bill


def crate(component: Component) -> str:
    """A component of a bill as `<name> <version>`."""
    return f"{component.get('name')} {component.get('version')}"


def linked_crates(tree: str) -> set[str]:
    """The crates `cargo tree --prefix none -e normal -f '{p}'` prints, as
    `<name> <version>`."""
    found: set[str] = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= FIELDS and parts[1].startswith("v"):
            found.add(f"{parts[0]} {parts[1][1:]}")
    return found


def named_crates(notices: str) -> set[str]:
    """The crates the notices name, each on a line `- <name> <version>`."""
    return {line.strip()[2:] for line in notices.splitlines() if line.startswith("- ")}


def bill_crates(bill: Bill) -> set[str]:
    """The crates a CycloneDX bill of materials lists."""
    components = bill.get("components", [])
    return {crate(c) for c in components if c.get("type", "library") == "library"}


def differ(listed: set[str], links: set[str]) -> tuple[list[str], list[str]]:
    """What a list leaves out of the crates linked, and what it names that is not."""
    return sorted(links - listed), sorted(listed - links)


def said(what: str, missing: list[str], extra: list[str], linked_by: str) -> bool:
    """Prints whether `what` names exactly the crates `linked_by`; true when it does not."""
    if not missing and not extra:
        print(f"{what}: names exactly the crates {linked_by}")
        return False
    parts = [f"leaves out {', '.join(missing)}"] if missing else []
    parts += [f"names {', '.join(extra)}, which the program does not link"] if extra else []
    print(f"{what}: {'; '.join(parts)}, where it names exactly the crates {linked_by}")
    return True


def notices(
    release: Release,
    page: Path,
    out: Path,
    cargo: str = "cargo",
    links: Callable[[str], set[str]] = linked,
) -> None:
    """Writes the notices into `out`: makes its folder, has `cargo about generate` write the
    notices of the crates that the program links, refuses them unless they name exactly the
    crates that it links on any released target (`links`), and only then adds `page`, the
    notices of what the web page bundles, byte for byte. The page's file may hold lines of
    the crates' shape, so they are held before it is added. Empty notices name no crate,
    and are refused."""
    out = out.resolve()
    out.parent.mkdir(parents=True, exist_ok=True)
    command = [cargo, "about", "generate", "--locked", "--config", "packaging/notices/about.toml"]
    command += ["--manifest-path", "crates/hosts/kinegraph/Cargo.toml", "-o", str(out)]
    command += ["packaging/notices/notices.hbs"]
    ended = subprocess.run(command, cwd=ROOT, check=False).returncode
    if ended != 0:
        sys.exit(f"package.py: `cargo about generate` ended with {ended}; its lines above say why.")
    if not out.is_file():
        sys.exit(f"package.py: `cargo about generate` ended with 0 and wrote no `{out}`.")
    named = named_crates(out.read_text(encoding="utf-8"))
    everywhere = {name for p in release.platforms for name in links(p["target"])}
    if said(out.name, *differ(named, everywhere), "the program links"):
        sys.exit("package.py: the notices do not name the crates the program links.")
    if not page.is_file():
        sys.exit(f"package.py: the page's build wrote no `{page}`, the notices of what it bundles.")
    with out.open("ab") as written:
        written.write(f"\n{'-' * 78}\nThe web page\n\n".encode())
        written.write(page.read_bytes())


def boms_cover(release: Release, bills: Path, links: Callable[[str], set[str]] = linked) -> None:
    """Refuses a platform's bill that does not name exactly the crates that the binary of
    that platform links (`links`), but the program itself, which is the bill's subject. A
    platform with no bill is refused."""
    program = {f"{PROGRAM} {release.version}"}
    failed = False
    for p in release.platforms:
        target = p["target"]
        name = bill_name(release, target)
        if not (bills / name).is_file():
            sys.exit(
                f"package.py: `{bills}` holds no `{name}`: `boms` writes one for each platform."
            )
        bill = json.loads((bills / name).read_text(encoding="utf-8"))
        found = differ(bill_crates(bill), links(target) - program)
        failed = said(name, *found, f"the program links on {target}") or failed
    if failed:
        sys.exit("package.py: a bill does not name the crates its platform links.")
