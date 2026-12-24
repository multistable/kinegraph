# SPDX-License-Identifier: Apache-2.0
"""The cases of the bills of materials and of the notices, each held to what is linked."""

import contextlib
import io
import json
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

from producer.bills import (
    Bill,
    bill_crates,
    bill_name,
    boms_cover,
    cut,
    differ,
    linked_crates,
    named_crates,
    notices,
)
from producer.image_cases import refused
from producer.release import ROOT, Release

Cases = list[tuple[str, bool]]


def bills_cases(release: Release) -> Cases:
    """Every case of the bills and of the notices."""
    return (
        cover_cases()
        + notices_written_cases(release)
        + tree_cases(release)
        + boms_cover_cases(release)
    )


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
            (
                "`differ` names a crate that a list holds and the program does not link "
                "(a bill the release makes holds none: `boms` cuts it to what is linked)"
            ),
            differ(bill_crates(wide), program) == ([], ["h2 0.4.20"]),
        ),
    ]


# A `cargo` that answers `about generate` alone, and ends with 2 for any other: it writes
# into its `-o` the file `written` beside it, where there is one, and its arguments into
# `asked`, and ends with what `code` holds.
PLANTED_CARGO = """#!/bin/sh
here=$(dirname "$0")
printf '%s\\n' "$@" > "$here/asked"
[ "$1 $2" = "about generate" ] || { echo "planted: no tree" >&2; exit 2; }
while [ $# -gt 0 ]; do [ "$1" = -o ] && out=$2; shift; done
[ -f "$here/written" ] && cp "$here/written" "$out"
exit "$(cat "$here/code")"
"""
# The arguments that the workflows gave cargo-about, each on its line, with the notices'.
ABOUT = (
    "about\ngenerate\n--locked\n--config\npackaging/notices/about.toml\n--manifest-path\n"
    "crates/hosts/kinegraph/Cargo.toml\n-o\n{out}\npackaging/notices/notices.hbs\n"
)
SEPARATOR = "\n" + "-" * 78 + "\nThe web page\n\n"


# Runs `linked`, in a process of its own, on the target and with the `cargo` that its
# arguments after the folder of `producer` give.
LINKED = (
    "import sys; sys.path.insert(0, sys.argv[1]); from producer.bills import linked; "
    "linked(sys.argv[2], sys.argv[3])"
)


def stubbed_links(release: Release) -> Callable[[str], set[str]]:
    """What the program links on a target, as the notices' cases stub it: `serde` on every
    platform, `memchr` on the last alone and `itoa` on the first alone."""
    first, last = release.platforms[0]["target"], release.platforms[-1]["target"]

    def links(target: str) -> set[str]:
        """What the program links on `target`, as the stub has it."""
        linked = {"serde 1.0.0"}
        if target == last:
            linked.add("memchr 2.7.0")
        if target == first:
            linked.add("itoa 1.0.0")
        return linked

    return links


def tree_cases(release: Release) -> Cases:
    """The case of a `cargo tree` that fails, run in a process of its own with a planted
    `cargo`, so that what it writes to standard error can be read."""
    last = release.platforms[-1]["target"]
    with tempfile.TemporaryDirectory() as folder:
        cargo = Path(folder) / "cargo"
        cargo.write_text(PLANTED_CARGO, encoding="utf-8")
        cargo.chmod(0o755)
        (Path(folder) / "code").write_text("0", encoding="utf-8")
        tree = subprocess.run(
            [sys.executable, "-I", "-c", LINKED, str(ROOT / "packaging"), last, str(cargo)],
            check=False,
            capture_output=True,
            text=True,
        )
    ended = f"`cargo tree` of what the program links on {last} ended with 2"
    return [
        (
            "a `cargo tree` that fails is refused, with how it ended, under its own lines",
            tree.returncode == 1
            and ended in tree.stderr
            and "planted: no tree" in tree.stderr
            and tree.stderr.index("planted: no tree") < tree.stderr.index(ended),
        )
    ]


def notices_written_cases(release: Release) -> Cases:
    """The cases of `notices`, each with a planted `cargo` and what is linked stubbed: the
    last platform alone links `memchr`, and the first alone `itoa`, so that the notices are
    held to the crates of any platform, and not of one platform or of every one."""
    links = stubbed_links(release)
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        cargo = root / "cargo"
        cargo.write_text(PLANTED_CARGO, encoding="utf-8")
        cargo.chmod(0o755)
        page = root / "licenses.md"
        page.write_bytes(b"# The page\r\n\xff\n")
        out = root / "made" / "THIRD-PARTY-NOTICES"

        def written(text: str | None, *, code: int = 0, page: Path = page, words: str = "") -> bool:
            """Whether `notices` refuses, with `words`, `cargo-about` having written `text`,
            or nothing where it is none, and ended with `code`."""
            (root / "written").unlink(missing_ok=True)
            if text is not None:
                (root / "written").write_text(text, encoding="utf-8")
            (root / "code").write_text(str(code), encoding="utf-8")
            out.unlink(missing_ok=True)
            with contextlib.redirect_stdout(io.StringIO()):
                return refused(lambda: notices(release, page, out, str(cargo), links), words)

        held = not written("- serde 1.0.0\n- memchr 2.7.0\n- itoa 1.0.0\n")
        made = out.read_bytes() if out.is_file() else b""
        asked = (root / "asked").read_text(encoding="utf-8")
        page.write_text("# The page\n- memchr 2.7.0\n", encoding="utf-8")
        return [
            (
                (
                    "notices that name every crate linked on any platform pass, the page's "
                    "after them as its bytes are, into a folder made for them"
                ),
                held
                and made
                == f"- serde 1.0.0\n- memchr 2.7.0\n- itoa 1.0.0\n{SEPARATOR}".encode()
                + b"# The page\r\n\xff\n",
            ),
            (
                "cargo-about is asked with the arguments that the workflows gave it",
                asked == ABOUT.format(out=out.resolve()),
            ),
            (
                "notices of a cargo-about that ended in failure are refused",
                written("- serde 1.0.0\n- memchr 2.7.0\n- itoa 1.0.0\n", code=1),
            ),
            ("empty notices are refused", written("")),
            (
                "a cargo-about that ends with 0 and writes nothing is refused for itself",
                written(None, words="ended with 0 and wrote no"),
            ),
            (
                "notices that leave a linked crate out are refused",
                written("- serde 1.0.0\n- itoa 1.0.0\n"),
            ),
            (
                "notices that name a crate the program does not link are refused",
                written("- serde 1.0.0\n- memchr 2.7.0\n- itoa 1.0.0\n- h2 0.4.20\n"),
            ),
            (
                "notices are held before the page is added, whose lines may name a crate",
                written("- serde 1.0.0\n- itoa 1.0.0\n"),
            ),
            (
                "notices with no page written are refused",
                written(
                    "- serde 1.0.0\n- memchr 2.7.0\n- itoa 1.0.0\n",
                    page=root / "none.md",
                    words="the page's build wrote no",
                ),
            ),
        ]


def boms_cover_cases(release: Release) -> Cases:
    """The cases of `boms-cover` as the release runs it, with what is linked stubbed."""
    links = {"serde 1.0.0", "memchr 2.7.0"}
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)

        def bills(*crates: str) -> bool:
            """Whether `boms-cover` refuses, the first platform's bill naming `crates` and
            each other's exactly what is linked."""
            for at, p in enumerate(release.platforms):
                named = crates if at == 0 else sorted(links)
                components = [
                    {"type": "library", "name": n, "version": v}
                    for n, v in (crate.split() for crate in named)
                ]
                (root / bill_name(release, p["target"])).write_text(
                    json.dumps({"components": components}), encoding="utf-8"
                )
            with contextlib.redirect_stdout(io.StringIO()):
                return refused(lambda: boms_cover(release, root, lambda _: links), "")

        def missing() -> bool:
            """Whether `boms-cover` refuses, with what to do, where the last bill is gone."""
            bills("serde 1.0.0", "memchr 2.7.0")
            (root / bill_name(release, release.platforms[-1]["target"])).unlink()
            with contextlib.redirect_stdout(io.StringIO()):
                return refused(
                    lambda: boms_cover(release, root, lambda _: links), "`boms` writes one"
                )

        return [
            (
                "bills that name exactly what each platform links pass",
                not bills("serde 1.0.0", "memchr 2.7.0"),
            ),
            ("a platform's bill that leaves a linked crate out is refused", bills("serde 1.0.0")),
            (
                "a platform with no bill is refused",
                missing(),
            ),
            (
                "a platform's bill that names a crate its platform does not link is refused",
                bills("serde 1.0.0", "memchr 2.7.0", "h2 0.4.20"),
            ),
        ]
