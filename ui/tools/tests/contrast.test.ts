// SPDX-License-Identifier: Apache-2.0
// The contrast of the committed pairs in both themes, and the measure that it is taken with.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import {
  failures,
  luminance,
  measure,
  type Pair,
  pairs,
  ratio,
  TEXT_BAR,
} from "../src/contrast.ts";
import { read, resolve, type Table, type Theme, THEMES } from "../src/table.ts";

const FOUNDATIONS = new URL("../../design-system/foundations/", import.meta.url);
const taken = read(readFileSync(new URL("tokens.json", FOUNDATIONS), "utf8"));
const TABLE: Table =
  taken.kind === "taken"
    ? taken.table
    : { colours: [], shadows: [], plain: [], fonts: [], faces: [], styles: [] };
const LISTED = pairs(readFileSync(new URL("contrast.json", FOUNDATIONS), "utf8"));

/** Returns the pairs below their bar, each with its theme. */
function below(listed: readonly Pair[]): string[] {
  return measure(TABLE, listed)
    .filter(({ pair, ratio: measured }) => measured < pair.need)
    .map(({ pair, theme }) => `${theme}: ${pair.front} beside ${pair.beside}`);
}

/** Returns a colour's relative luminance in a theme; a colour that the table lacks is NaN. */
function lightness(name: string, theme: Theme): number {
  const hex = resolve(TABLE.colours, name, theme);
  return hex === undefined ? Number.NaN : luminance(hex);
}

/**
 * Every text pair holds 4.5 : 1 in both themes, large text too.
 *
 * Scenario: each text pair of `contrast.json` is measured in the light and the dark theme.
 *
 * Expected behavior:
 * - there are 16 text pairs, each needing 4.5 : 1;
 * - none is below it, in either theme.
 */
test("every text pair holds 4.5 : 1 in both themes", () => {
  const text = LISTED.filter(({ draws }) => draws === "text");

  expect(text.map(({ need }) => need)).toEqual(Array.from({ length: 16 }, () => TEXT_BAR));
  expect(below(text)).toEqual([]);
});

/**
 * Every mark that a person needs holds 3 : 1 in both themes; decoration is listed and needs nothing.
 *
 * Scenario: each mark of `contrast.json` is measured in the light and the dark theme.
 *
 * Expected behavior:
 * - there are 12 marks that need 3 : 1, and 3 of decoration;
 * - none is below its need, in either theme.
 */
test("every mark that a person needs holds 3 : 1 in both themes", () => {
  const marks = LISTED.filter(({ draws }) => draws !== "text");

  expect(marks.filter(({ need }) => need === 3)).toHaveLength(12);
  expect(marks.filter(({ need }) => need === 0)).toHaveLength(3);
  expect(below(marks)).toEqual([]);
});

/**
 * A readout's plate is darker than its figures, lit or not, in both themes.
 *
 * Scenario: the readout's plate and its two colours of figures are resolved in each theme.
 *
 * Expected behavior:
 * - in each theme, the plate's luminance is below that of each colour of figures.
 */
test("a readout's plate is darker than its figures, in both themes", () => {
  const darker = THEMES.flatMap((theme) =>
    ["readout-figure", "readout-lit"].map(
      (figure) => lightness("readout-plate", theme) < lightness(figure, theme),
    ),
  );

  expect(darker).toEqual([true, true, true, true]);
});

/**
 * The ratio is WCAG's: the lighter's relative luminance over the darker's, each plus 0.05.
 *
 * Scenario: three pairs whose ratios WCAG states are measured, one in both orders.
 *
 * Expected behavior:
 * - black and white are 21 : 1, in either order;
 * - a colour beside itself is 1 : 1;
 * - #767676 on white is 4.54 : 1, the lightest grey that passes 4.5 : 1.
 */
test("the ratio is WCAG's", () => {
  expect([ratio("#000000", "#ffffff"), ratio("#ffffff", "#000000")]).toEqual([21, 21]);
  expect(ratio("#5a5a5a", "#5a5a5a")).toBe(1);
  expect(ratio("#767676", "#ffffff").toFixed(2)).toBe("4.54");
});

/**
 * A pair below its bar, or naming a colour that the table lacks, is a failure.
 *
 * Scenario: the committed pairs are planted with a text pair of muted ink on a surface at a bar
 * of 7 : 1, and a mark of a colour that the table lacks.
 *
 * Expected behavior:
 * - the committed pairs have no failure;
 * - the planted pair fails in a theme, and the lacking colour is named.
 */
test("a pair below its bar, or of no colour, is a failure", () => {
  const planted: Pair[] = [
    { front: "ink-muted", beside: "surface", need: 7, draws: "text" },
    { front: "paper-0", beside: "ground", need: 3, draws: "a mark" },
  ];

  const found = failures(TABLE, planted);

  expect(failures(TABLE, LISTED)).toEqual([]);
  expect(found.some((line) => line.includes("ink-muted beside surface"))).toBe(true);
  expect(found.some((line) => line.includes("`paper-0`, which is no colour"))).toBe(true);
});
