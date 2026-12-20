// SPDX-License-Identifier: Apache-2.0
// The generated pages: how the kit's classes are read, and how a design rule enters the index.
import { expect, test } from "vitest";

import { leaf } from "../src/leaves.ts";
import { kitHeadings, rulesPage, tokensPage } from "../src/pages.ts";
import { family, palette, small, tableOf, TYPE } from "./helpers/small.ts";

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
 * The kit's classes are read under its headings, as a CSS parser reads what the sheet copies: each
 * class under the first heading whose rules name it, once, whole; a comment names none.
 *
 * Scenario: a kit with a head, a class before any heading, and headings, one of whose rules names a
 * class of another again, is read, and then the same kit after a byte-order mark. The head holds a
 * rule after its comment, then a line of spaces and a note of one line, as a heading is written.
 * Among its lines are notes: one after a rule, one on its own line with no empty line before it,
 * one of two lines after an empty line, which names a class, and one after an empty line inside a
 * rule. A rule stands inside `@media`, and another inside a rule. There are a heading with a space
 * after it, a heading of one character, and classes of a digit, of one character, of a capital, of
 * `_` and of an escaped `/`, beside one `k-` alone. A second kit opens its parts with a heading,
 * straight after the head, and is read with and without a byte-order mark; a third has no empty
 * line, and so no head.
 *
 * Expected behavior:
 * - the head names no heading and no class, as the sheet copies nothing of it;
 * - a byte-order mark changes nothing;
 * - a heading straight after the head is a heading, after the empty line that ends the head; a
 *   kit's first comment, with no empty line in the kit, is none;
 * - what comes before the first heading stands under `base`;
 * - a comment at the sheet's top level, of one line, after an empty line, is a heading, read
 *   without the spaces around it; no note is;
 * - a class is listed exactly when a rule names it, wherever the rule stands, whole and unescaped,
 *   under the first heading whose rules name it.
 */
test("the kit's classes are read under its headings", () => {
  const kit = [
    "/* The head: .k-head names no class. */",
    ".k-headrule { gap: 0; }",
    "   ",
    "/* a note in the head */",
    "",
    ".k-board { margin: 0; }",
    "",
    "/* chip: a state */ ",
    ".k-chip, .k-chip.is-focus { gap: 4px; }",
    ".k-stop { gap: 0; } /* for the dial */",
    ".k-stop-guard { gap: 0; }",
    "/* a note on its own line */",
    ".k-node .k-chip { gap: 2px; }",
    "",
    "/* two lines,",
    "   .k-ghost too */",
    ".k-a1 {",
    "",
    "  /* inside */",
    "  gap: 1px;",
    "}",
    ".k-a, .k- { gap: 0; }",
    String.raw`.k-node--upstream_failed, .k-Tab, .k-w-1\/2 { gap: 0; }`,
    "@media (min-width: 1px) { .k-wide { gap: 0; } }",
    ".k-outer { gap: 0; .k-inner { gap: 0; } }",
    "",
    "/* x */",
    ".k-x { gap: 0; }",
  ].join("\n");

  const first = "/* The head. */\n\n/* first */\n.k-first { gap: 0; }\n";

  const read = [kit, `\uFEFF${kit}`].map((text) => kitHeadings(text));
  const opened = [first, `\uFEFF${first}`].map((text) => kitHeadings(text));
  const headless = kitHeadings("/* no head */\n.k-a { gap: 0; }\n");

  const opening = {
    kind: "taken",
    headings: [
      ["base", []],
      ["first", ["k-first"]],
    ],
  };
  expect(opened).toEqual([opening, opening]);
  expect(headless).toEqual({ kind: "taken", headings: [["base", ["k-a"]]] });
  expect(read[1]).toEqual(read[0]);
  expect(read[0]).toEqual({
    kind: "taken",
    headings: [
      ["base", ["k-board"]],
      [
        "chip: a state",
        [
          "k-chip",
          "is-focus",
          "k-stop",
          "k-stop-guard",
          "k-node",
          "k-a1",
          "k-a",
          "k-",
          "k-node--upstream_failed",
          "k-Tab",
          "k-w-1/2",
          "k-wide",
          "k-outer",
          "k-inner",
        ],
      ],
      ["x", ["k-x"]],
    ],
  });
});

/**
 * A kit that the CSS parser or the selector parser cannot read, in what the sheet copies, is
 * refused at its line of the file, the head counted; the head, which the sheet does not copy, is
 * not read.
 *
 * Scenario: two kits, each with a head of two lines, are read: one leaves a block open, and one
 * holds a selector that the CSS parser takes and the selector parser does not. A third leaves a
 * block open in its head, and a fourth leaves one open after a head that a line break opens.
 *
 * Expected behavior:
 * - the first is refused at the line where the open block starts, with the CSS parser's reason;
 * - the second is refused at the line of the rule, with the selector parser's reason;
 * - the third is taken, with the classes of its parts;
 * - the fourth is refused at its line, the line break counted.
 */
test("a kit that a parser cannot read is refused at its line", () => {
  const head = "/* SPDX */\n/* The head. */\n\n.k-a { gap: 0; }\n\n/* x */\n";

  expect([
    kitHeadings(`${head}.k-b { gap: 0;\n`),
    kitHeadings(`${head}.k-c:: { gap: 0; }\n`),
    kitHeadings("/* SPDX */\n.k-open { gap: 0;\n\n.k-a { gap: 0; }\n"),
    kitHeadings("\n/* SPDX */\n\n.k-b { gap: 0;\n"),
  ]).toEqual([
    { kind: "refused", line: 7, says: "`kit.css` cannot be read at line 7: Unclosed block" },
    {
      kind: "refused",
      line: 7,
      says: "`kit.css` cannot be read at line 7: Expected a pseudo-class or pseudo-element.",
    },
    { kind: "taken", headings: [["base", ["k-a"]]] },
    { kind: "refused", line: 4, says: "`kit.css` cannot be read at line 4: Unclosed block" },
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
