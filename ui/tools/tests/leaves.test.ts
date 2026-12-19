// SPDX-License-Identifier: Apache-2.0
// The leaves: how one is read, and each fault of a leaf, a link or an ID that the checks find.
import { expect, test } from "vitest";

import { idFaults, leaf, leafFaults, LINE_CAP, linkFaults, type Look } from "../src/leaves.ts";

const TESTS = "ui/tools/tests/colour.test.ts";

/** Returns what the checks see of a small repository: a test file, a covered file and a leaf. */
function small(): Look {
  const files = new Map([
    [TESTS, 'test("ink holds", () => {});'],
    ["ui/design-system/foundations/tokens.json", "{}"],
    ["ui/design-system/foundations/colour.md", ""],
  ]);
  return { exists: (path) => files.has(path), read: (path) => files.get(path) };
}

/** Returns a leaf's text, with the lines given in place of its covers and its one design rule. */
function written(covers: string, rule: readonly string[]): string {
  return ["---", covers, "---", "", "# Colour", "", "Holds the colours.", "", ...rule, ""].join(
    "\n",
  );
}

const COVERS = "covers:\n  - ui/design-system/foundations/tokens.json";
const RULE = [
  "### DS-COLOUR-001 Ink is dark",
  "",
  "Ink is the darkest colour.",
  "**Why:** text is read.",
  `**Held by:** the test "ink holds" in \`${TESTS}\`.`,
];

/**
 * A leaf is read: what it covers, its title and each design rule with its reason and its holder.
 *
 * Scenario: a leaf with one covered file and one design rule is read.
 *
 * Expected behavior:
 * - its covers, title and line count are read;
 * - its design rule's ID, area, title, reason and holder are read;
 * - it has no fault.
 */
test("a leaf is read whole", () => {
  const read = leaf("ui/design-system/foundations/colour.md", written(COVERS, RULE));

  expect([read.covers, read.title, read.lines]).toEqual([
    ["ui/design-system/foundations/tokens.json"],
    "Colour",
    14,
  ]);
  expect(read.rules).toEqual([
    {
      id: "DS-COLOUR-001",
      area: "COLOUR",
      title: "Ink is dark",
      why: "text is read.",
      heldBy: `the test "ink holds" in \`${TESTS}\`.`,
    },
  ]);
  expect(leafFaults([read], small())).toEqual([]);
});

/**
 * Each fault of a leaf is found: its size, its covers, its IDs and what holds its design rules.
 *
 * Scenario: the leaf is planted with one fault at a time.
 *
 * Expected behavior:
 * - each planted leaf has a fault, and the fault names what is wrong.
 */
test("a planted leaf fault is found", () => {
  const path = "ui/design-system/foundations/colour.md";
  const other = ["### DS-TYPE-001 Text is B612", "**Why:** one face.", "**Held by:** a reader."];
  const planted: [string, string, string][] = [
    [
      "lines, over the",
      COVERS,
      [...Array.from({ length: LINE_CAP }, () => ""), ...RULE].join("\n"),
    ],
    ["opens with no `covers:`", "title: Colour", RULE.join("\n")],
    [
      "which does not exist",
      "covers:\n  - ui/design-system/foundations/gone.json",
      RULE.join("\n"),
    ],
    ["more than one area", COVERS, [...RULE, ...other].join("\n")],
    ["another design rule's ID", COVERS, [...RULE, ...RULE].join("\n")],
    ["lacks its **Why:**", COVERS, RULE.slice(0, 3).join("\n")],
    ["no test of", COVERS, RULE.join("\n").replace("ink holds", "ink is dark")],
    ["names no test", COVERS, RULE.join("\n").replace(/the test .*/u, "care.")],
  ];

  const missed = planted.filter(
    ([fault, covers, rule]) =>
      !leafFaults([leaf(path, written(covers, rule.split("\n")))], small())
        .join("\n")
        .includes(fault),
  );

  expect(missed).toEqual([]);
});

/**
 * A link that leads to no file of the repository is found; an outside address and an anchor are not.
 *
 * Scenario: a page in `ui/design-system/` links to a file that exists, one that does not, an
 * anchor of its own and an outside address.
 *
 * Expected behavior:
 * - the link to the missing file alone is found.
 */
test("a link to no file is found", () => {
  const page = [
    "[tokens](foundations/tokens.json)",
    "[gone](foundations/gone.md#why)",
    "[here](#why)",
    "[WCAG](https://www.w3.org/TR/WCAG22/)",
  ].join("\n");

  expect(linkFaults("ui/design-system/README.md", page, small())).toEqual([
    "ui/design-system/README.md: links to foundations/gone.md, which does not exist",
  ]);
});

/**
 * An ID that no leaf holds is found, once, wherever a file names it.
 *
 * Scenario: a board names an ID that a leaf holds, and twice one that none does.
 *
 * Expected behavior:
 * - the unknown ID is found once.
 */
test("an ID that no leaf holds is found", () => {
  const board = "<p>DS-COLOUR-001</p><p>DS-COLOUR-404</p><p>DS-COLOUR-404</p>";

  expect(idFaults("board.dc.html", board, new Set(["DS-COLOUR-001"]))).toEqual([
    "board.dc.html: names DS-COLOUR-404, which no leaf holds",
  ]);
});
