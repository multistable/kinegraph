// SPDX-License-Identifier: Apache-2.0
// The generated pages: how the kit's parts are read, and how a design rule enters the index.
import { expect, test } from "vitest";

import { leaf } from "../src/leaves.ts";
import { kitParts, rulesPage } from "../src/pages.ts";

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
