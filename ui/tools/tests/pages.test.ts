// SPDX-License-Identifier: Apache-2.0
// The generated pages: how the kit's parts are read, and how a design rule enters the index.
import { expect, test } from "vitest";

import { leaf } from "../src/leaves.ts";
import { kitParts, rulesPage, tokensPage } from "../src/pages.ts";
import { family, palette, small, tableOf, TYPE } from "./small.ts";

/** Returns the number of cells of a row of a Markdown table: its `|` that no backslash escapes, less one. */
function cellsOf(line: string): number {
  return (line.match(/(?<!\\)(?:\\\\)*\|/gu) ?? []).length - 1;
}

/** Returns, for each table of a page, whether every row has as many cells as its heading. */
function whole(page: string): boolean[] {
  return page
    .split("\n\n")
    .filter((block) => block.startsWith("|"))
    .map((table) =>
      table.split("\n").every((line, _, all) => cellsOf(line) === cellsOf(all[0] ?? "")),
    );
}

/**
 * The kit's parts are read under their headings, each class under the first part that names it. A
 * heading is a line that is one comment, of a text of one character or more; a class is `k-` or
 * `is-`, then letters, digits, `-` and `_`.
 *
 * Scenario: a kit with a head comment, a class before any heading, and parts, one of which names a
 * class of another again, is read. Among its lines are a comment after a rule and one before a
 * rule, an empty comment, a heading of one character, classes of a digit, of one character, of a
 * capital and of `_`, and a `.k-` that names nothing.
 *
 * Expected behavior:
 * - the head comment names no part;
 * - what comes before the first heading is the part `base`;
 * - a comment that shares its line with a rule, or holds no text, is no heading;
 * - each class stands under the first part that names it, once, whole.
 */
test("the kit's parts are read under their headings", () => {
  const kit = [
    "/* The head: .k-head names no part. */",
    "",
    ".k-board { margin: 0; }",
    "/* chip: a state */",
    ".k-chip, .k-chip.is-focus { gap: 4px; }",
    "/* node */",
    ".k-node .k-chip { gap: 2px; } /* a note */",
    "/* a note */ .k-a1 { gap: 1px; }",
    "/*  */",
    ".k-a, .k- { gap: 0; }",
    ".k-node--upstream_failed, .k-Tab { gap: 0; }",
    "/* x */",
    ".k-x { gap: 0; }",
  ].join("\n");

  expect(kitParts(kit)).toEqual([
    ["base", ["k-board"]],
    ["chip: a state", ["k-chip", "is-focus"]],
    ["node", ["k-node", "k-a1", "k-a", "k-node--upstream_failed", "k-Tab"]],
    ["x", ["k-x"]],
  ]);
});

/**
 * The index of design rules has a row for each design rule, whose `|` cannot break the table.
 *
 * Scenario: the index, in the design system's folder, is written from a leaf of two design rules:
 * the first's holder holds a `|`, and the second has no holder.
 *
 * Expected behavior:
 * - each row names the ID, the title and the leaf by a link from the index's folder;
 * - the `|` is escaped;
 * - a design rule with no holder has an empty cell, which the check of the leaves refuses.
 */
test("a design rule enters the index, escaped", () => {
  const read = leaf(
    "ui/design-system/foundations/colour.md",
    [
      "# Colour",
      "### DS-COLOUR-001 Ink",
      "**Why:** read.",
      "**Held by:** a reader | care.",
      "### DS-COLOUR-002 Paper",
      "**Why:** read.",
    ].join("\n"),
  );

  const page = rulesPage([read], "ui/design-system");

  expect(page).toContain(
    "| DS-COLOUR-001 | Ink | [foundations/colour.md](foundations/colour.md) | a reader \\| care. |",
  );
  expect(page).toContain(
    "| DS-COLOUR-002 | Paper | [foundations/colour.md](foundations/colour.md) |  |",
  );
});

/**
 * A text of a source stays in its cell, whatever it holds: a line break is a space, as Markdown
 * reads one inside a paragraph, and a `|` is escaped unless a backslash escapes it already.
 *
 * Scenario: the design tokens' page is written from a table whose colours' usages hold a carriage
 * return alone and a line feed, and an escaped `|`, and from a pair whose text holds a carriage
 * return and line feed, a `|`, and a `|` after an escaped backslash.
 *
 * Expected behavior:
 * - every row of every table of the page has as many cells as its heading;
 * - each text is written on its row, its breaks as spaces and each `|` escaped once.
 */
test("a text of a source stays in its cell", () => {
  const table = tableOf(
    small(
      palette(
        ["white", "#ffffff", "Raw. White,\ras\npaper."],
        ["black", "#000000", String.raw`Raw. Black \| ink.`],
      ),
    ),
  );
  const draws = String.raw`Text` + "\r\n" + String.raw`on paper | ink \\| more.`;

  const page = tokensPage(table, [{ front: "black", beside: "white", need: 4.5, draws }]);

  expect(whole(page)).toEqual([true, true, true, true, true, true, true, true]);
  expect([
    page.includes("| Raw. White, as paper. |"),
    page.includes(String.raw`| Raw. Black \| ink. |`),
    page.includes(String.raw`| Text on paper \| ink \\\| more. |`),
  ]).toEqual([true, true, true]);
});

/**
 * Every name on the design tokens' page is written as code, so that a `_` in it is no emphasis.
 *
 * Scenario: the page is written from a table whose plain family, design token, face, font stack,
 * font's family and file, and style's face each hold a `_`.
 *
 * Expected behavior:
 * - each family's heading, and each face, stack, family, file and style's face, is code.
 */
test("every name on the design tokens' page is code", () => {
  const font = { family: "Face_One", file: "fonts/Face_One.ttf", weight: "400", style: "normal" };
  const body = { name: "body", fontSize: "14px", lineHeight: 1.4, fontWeight: 400, usage: "Text." };
  const table = tableOf(
    small({
      type: {
        ...TYPE,
        fonts: [font],
        families: { text_body: "'Face_One', system-ui" },
        groups: [{ family: "text_body", styles: [body] }],
      },
      space_s: family(["gap_s", "4px"]),
    }),
  );

  const page = tokensPage(table, []).split("\n\n");

  expect(page.filter((block) => block.startsWith("## "))).toEqual([
    "## `color`",
    "## Contrast",
    "## `type`",
    "## `shadow`",
    "## `spacing`",
    "## `duration`",
    "## `space_s`",
  ]);
  expect(page.join("\n")).toContain("| `text_body` | `'Face_One', system-ui` |");
  expect(page.join("\n")).toContain("| `Face_One` | `fonts/Face_One.ttf` | 400 | normal |");
  expect(page.join("\n")).toContain("| `k-body` | `text_body` | 14px |");
});

/**
 * A link of a design rule's title or holder leads from the index where it led from the leaf.
 *
 * Scenario: the index, in the design system's folder, is written from a leaf in `foundations/`
 * whose rule's title links to a leaf beside it, and whose holder links to a leaf beside it with an
 * anchor, to the README a folder up, to an anchor of the leaf alone, to a page on the web, and,
 * in a code span, to a file.
 *
 * Expected behavior:
 * - each link to a file leads from the index's folder, its anchor kept, and the anchor alone
 *   leads to the leaf;
 * - the page on the web and the link in code are as written.
 */
test("a design rule's links lead from the index where they led from its leaf", () => {
  const read = leaf(
    "ui/design-system/foundations/colour.md",
    [
      "# Colour",
      "### DS-COLOUR-001 Ink, as [type](type.md) says",
      "**Why:** read.",
      "**Held by:** a reader, as [scale](type.md#scale), [the README](../README.md), [this](#why), " +
        "[WCAG](https://www.w3.org/TR/WCAG22/) and `[code](kept.md)` say.",
    ].join("\n"),
  );

  const page = rulesPage([read], "ui/design-system");

  expect(page).toContain(
    "| DS-COLOUR-001 | Ink, as [type](foundations/type.md) says | [foundations/colour.md](foundations/colour.md) | " +
      "a reader, as [scale](foundations/type.md#scale), [the README](README.md), " +
      "[this](foundations/colour.md#why), [WCAG](https://www.w3.org/TR/WCAG22/) and `[code](kept.md)` say. |",
  );
});
