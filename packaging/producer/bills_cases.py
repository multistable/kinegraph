# SPDX-License-Identifier: Apache-2.0
"""The cases of the bills of materials and of the notices held to them."""

import contextlib
import io
import json
import tempfile
from pathlib import Path

from producer.bills import (
    Bill,
    bill_crates,
    bill_name,
    cut,
    differ,
    linked_crates,
    named_crates,
    notices_cover,
)
from producer.image_cases import refused
from producer.release import Release

Cases = list[tuple[str, bool]]


def bills_cases(release: Release) -> Cases:
    """Every case of the bills and the cover check."""
    return cover_cases() + cover_check_cases(release)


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


def cover_check_cases(release: Release) -> Cases:
    """The cases of `notices-cover` as the release runs it, with what is linked stubbed."""
    links = {"serde 1.0.0", "memchr 2.7.0"}
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        notices = root / "notices"
        for p in release.platforms:
            components = [
                {"type": "library", "name": n, "version": v}
                for n, v in (crate.split() for crate in sorted(links))
            ]
            (root / bill_name(release, p["target"])).write_text(
                json.dumps({"components": components}), encoding="utf-8"
            )

        def cover(text: str) -> bool:
            notices.write_text(text, encoding="utf-8")
            with contextlib.redirect_stdout(io.StringIO()):
                return refused(lambda: notices_cover(release, notices, root, lambda _: links), "")

        held = [
            (
                "notices that name every linked crate pass the cover check",
                not cover("- serde 1.0.0\n- memchr 2.7.0\n"),
            ),
            ("empty notices are refused by the cover check", cover("")),
            (
                "notices that leave a linked crate out are refused by the cover check",
                cover("- serde 1.0.0\n"),
            ),
        ]
        first = root / bill_name(release, release.platforms[0]["target"])
        first.write_text(
            json.dumps({"components": [{"type": "library", "name": "serde", "version": "1.0.0"}]}),
            encoding="utf-8",
        )
        held.append(
            (
                "a platform's bill that leaves a linked crate out is refused by the cover check",
                cover("- serde 1.0.0\n- memchr 2.7.0\n"),
            )
        )
        return held
