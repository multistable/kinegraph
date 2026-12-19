// SPDX-License-Identifier: Apache-2.0
// The signal, amber, in the kit's parts for a person alone, as the design rule DS-COLOUR-001 says.
// A design token carries the signal when it resolves, by its aliases, to the colour of `signal` or
// of `signal-text` in a theme; which design tokens those are is read from `tokens.json`, never
// listed here.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import { read, resolve, type Table, THEMES } from "../src/table.ts";

const DESIGN = new URL("../../design-system/", import.meta.url);
const taken = read(readFileSync(new URL("foundations/tokens.json", DESIGN), "utf8"));
const TABLE: Table =
  taken.kind === "taken"
    ? taken.table
    : { colours: [], shadows: [], plain: [], fonts: [], faces: [], styles: [] };
const KIT = readFileSync(new URL("components/kit.css", DESIGN), "utf8");

/**
 * A selector of a part for a person: one that waits for a person, the count of them (a lit
 * readout), the act that moves it on, or the diamond of the mark of an approval or a held step.
 */
const PERSON = /person|k-readout--lit|k-mark \.d\b/u;
const COMMENT = /\/\*[\s\S]*?\*\//gu;
const RULE = /([^{}]+)\{([^{}]*)\}/gu;
const READ = /var\(--([\w-]+)\)/gu;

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

/** Returns each selector of a sheet that reads a signal design token, with the token. */
function signalReads(table: Table, sheet: string): string[][] {
  const signal = signalled(table);
  const rules = sheet.replaceAll(COMMENT, "").matchAll(RULE);
  return [...rules].flatMap(([, selector = "", body = ""]) =>
    [...body.matchAll(READ)]
      .filter(([, name = ""]) => signal.has(name))
      .map(([, name = ""]) => [selector.replaceAll(/\s+/gu, " ").trim(), name]),
  );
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
  const reads = signalReads(TABLE, KIT);

  expect(reads.map(([selector]) => selector)).toEqual(
    expect.arrayContaining([
      ".k-tone-person",
      ".k-mark .d",
      ".k-button--person",
      ".k-readout--lit .k-readout-plate",
      ".k-node--person .k-node-face",
    ]),
  );
  expect(reads.filter(([selector = ""]) => !PERSON.test(selector))).toEqual([]);
});

/**
 * A part that is not for a person, reading the signal by any of its names, is found.
 *
 * Scenario: a sheet fills a tab with the person's button fill, writes a chip in `signal-text`, and
 * fills a person's node as the kit does.
 *
 * Expected behavior:
 * - the tab and the chip are found, each with the design token that it reads;
 * - the person's node is not.
 */
test("the signal in a part not for a person is found", () => {
  const sheet = [
    ".k-tab { background: var(--button-person-fill); }",
    ".k-chip { color: var(--signal-text); border-color: var(--rule); }",
    ".k-node--person .k-node-face { background: var(--node-person-fill); }",
  ].join("\n");

  const found = signalReads(TABLE, sheet).filter(([selector = ""]) => !PERSON.test(selector));

  expect(found).toEqual([
    [".k-tab", "button-person-fill"],
    [".k-chip", "signal-text"],
  ]);
});
