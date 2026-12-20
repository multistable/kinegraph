// SPDX-License-Identifier: Apache-2.0
// The signal, amber, in the kit's parts for a person alone, as the design rule DS-COLOUR-001 says.
// A design token carries the signal when it resolves, by its aliases, to the colour of `signal` or
// of `signal-text` in a theme; which design tokens those are is read from `tokens.json`, never
// listed here.
import { readFileSync } from "node:fs";

import { parse } from "postcss";
import { expect, test } from "vitest";

import { resolve, type Table, THEMES } from "../src/table.ts";
import { nameOf, reads, valuesOf } from "../src/values.ts";
import { tableOf } from "./helpers/small.ts";

const DESIGN = new URL("../../design-system/", import.meta.url);
const TABLE = tableOf(readFileSync(new URL("foundations/tokens.json", DESIGN), "utf8"));
const KIT = readFileSync(new URL("components/kit.css", DESIGN), "utf8");

/**
 * A selector of a part for a person: one that waits for a person, the count of them (a lit
 * readout), the act that moves it on, or the diamond of the mark of an approval or a held firing.
 */
const PERSON = /person|k-readout--lit|k-mark \.d\b/u;

/** Returns the names of the design tokens that carry the signal in either theme. */
function signalled(table: Table): Set<string> {
  const colours = new Set(
    THEMES.flatMap((theme) =>
      ["signal", "signal-text"].map((name) => `${theme} ${resolve(table.colours, name, theme)}`),
    ),
  );
  return new Set(
    table.colours
      .filter(({ name }) =>
        THEMES.some((theme) => colours.has(`${theme} ${resolve(table.colours, name, theme)}`)),
      )
      .map(({ name }) => name),
  );
}

/**
 * Returns each selector of a sheet that reads a signal design token, with the design token: each
 * selector of a rule's list on its own, as postcss splits it, and each `var()` as the check
 * `boards` reads it.
 */
function signalReads(table: Table, sheet: string): string[][] {
  const signal = signalled(table);
  const found: string[][] = [];
  parse(sheet).walkRules((rule) => {
    const names = rule.nodes.flatMap((node) =>
      // A design token by its name in `tokens.json`, the custom property without its `--`.
      node.type === "decl" ? reads(valuesOf(node.value)).map((call) => nameOf(call).slice(2)) : [],
    );
    for (const selector of rule.selectors) {
      for (const name of names.filter((one) => signal.has(one))) {
        found.push([selector.replaceAll(/\s+/gu, " ").trim(), name]);
      }
    }
  });
  return found;
}

/**
 * The signal fills the kit's parts for a person alone.
 *
 * Scenario: each rule of `kit.css` that reads a design token resolving to the signal is found.
 *
 * Expected behavior:
 * - the person's button, node, tone, lit readout and the mark's diamond read one;
 * - every selector that reads one names a part for a person.
 */
test("the signal fills the kit's parts for a person alone", () => {
  const read = signalReads(TABLE, KIT);

  expect(read.map(([selector]) => selector)).toEqual(
    expect.arrayContaining([
      ".k-tone-person",
      ".k-mark .d",
      ".k-button--person",
      ".k-readout--lit .k-readout-plate",
      ".k-node--person .k-node-face",
    ]),
  );
  expect(read.filter(([selector = ""]) => !PERSON.test(selector))).toEqual([]);
});

/**
 * A part that is not for a person, reading the signal by any of its names, is found.
 *
 * Scenario: a sheet fills a tab with the person's button fill, writes a chip in `signal-text`, and
 * fills a person's node as the kit does; it writes a table's caption in `signal-text` in one list
 * with a person's node, a field's outline in `signal` with a fallback, and a tag, a crumb and a
 * badge in `signal-text` by a `var()` with a space after the name, one with a space before it, and
 * one in capitals.
 *
 * Expected behavior:
 * - the tab, the chip, the caption, the field, the tag, the crumb and the badge are found, each
 *   with the design token that it reads;
 * - the person's node is not, alone or in the caption's list.
 */
test("the signal in a part not for a person is found", () => {
  const sheet = [
    ".k-tab { background: var(--button-person-fill); }",
    ".k-chip { color: var(--signal-text); border-color: var(--rule); }",
    ".k-node--person .k-node-face { background: var(--node-person-fill); }",
    ".k-table caption, .k-node--person .k-node-face { color: var(--signal-text); }",
    ".k-field { outline-color: var(--signal, #000); }",
    ".k-tag { color: var(--signal-text ); }",
    ".k-crumb { color: var( --signal-text); }",
    ".k-badge { color: VAR(--signal-text); }",
  ].join("\n");

  const found = signalReads(TABLE, sheet).filter(([selector = ""]) => !PERSON.test(selector));

  expect(found).toEqual([
    [".k-tab", "button-person-fill"],
    [".k-chip", "signal-text"],
    [".k-table caption", "signal-text"],
    [".k-field", "signal"],
    [".k-tag", "signal-text"],
    [".k-crumb", "signal-text"],
    [".k-badge", "signal-text"],
  ]);
});
