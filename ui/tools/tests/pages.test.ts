// SPDX-License-Identifier: Apache-2.0
// The generated pages: how the kit's parts are read, and how a design rule enters the index.
import { expect, test } from "vitest";

import { leaf } from "../src/leaves.ts";
import { kitParts, rulesPage } from "../src/pages.ts";

/**
 * The kit's parts are read under their headings, each class under the first part that names it.
 *
 * Scenario: a kit with a head comment, a class before any heading, and two parts, the second of
 * which names a class of the first again, is read.
 *
 * Expected behavior:
 * - the head comment names no part;
 * - what comes before the first heading is the part `base`;
 * - each class stands under the first part that names it, once.
 */
test("the kit's parts are read under their headings", () => {
  const kit = [
    "/* The head: .k-head names no part. */",
    "",
    ".k-board { margin: 0; }",
    "/* chip: a state */",
    ".k-chip, .k-chip.is-focus { gap: 4px; }",
    "/* node */",
    ".k-node .k-chip { gap: 2px; }",
  ].join("\n");

  expect(kitParts(kit)).toEqual([
    ["base", ["k-board"]],
    ["chip: a state", ["k-chip", "is-focus"]],
    ["node", ["k-node"]],
  ]);
});

/**
 * The index of design rules has a row for each design rule, whose `|` cannot break the table.
 *
 * Scenario: the index is written from a leaf of one design rule whose holder holds a `|`.
 *
 * Expected behavior:
 * - the row names the ID, the title and the leaf by a link from the design system's folder;
 * - the `|` is escaped.
 */
test("a design rule enters the index, escaped", () => {
  const read = leaf(
    "ui/design-system/foundations/colour.md",
    "# Colour\n\n### DS-COLOUR-001 Ink\n\n**Why:** read.\n**Held by:** a reader | care.\n",
  );

  expect(rulesPage([read])).toContain(
    "| DS-COLOUR-001 | Ink | [foundations/colour.md](foundations/colour.md) | a reader \\| care. |",
  );
});
