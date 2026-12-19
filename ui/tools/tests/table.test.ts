// SPDX-License-Identifier: Apache-2.0
// The table of design tokens: what the Design System artifact takes whole, and the disagreements
// between its fields that the schema cannot see.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import { type DesignToken, read, resolve } from "../src/table.ts";
import { faults, family, palette, small, styled, TYPE, typed } from "./small.ts";

const COMMITTED = readFileSync(
  new URL("../../design-system/foundations/tokens.json", import.meta.url),
  "utf8",
);

/** Returns the colours of a table that is taken, and none of one that is refused. */
function colours(source: string): readonly DesignToken[] {
  const taken = read(source);
  return taken.kind === "taken" ? taken.table.colours : [];
}

/** Returns families of no design token, named `f0` onwards, as many as given. */
function families(count: number): Record<string, unknown> {
  return Object.fromEntries(Array.from({ length: count }, (_, at) => [`f${at}`, family()]));
}

/** Returns as many design tokens of `1px` as given, named `n0` onwards. */
function many(count: number): [string, unknown][] {
  return Array.from({ length: count }, (_, at): [string, unknown] => [`n${at}`, "1px"]);
}

/**
 * The committed table, and a small one in the same shape, are taken whole.
 *
 * Scenario: both tables are read.
 *
 * Expected behavior:
 * - both are taken;
 * - the committed table's 77 colours are all there.
 */
test("the committed table is taken whole", () => {
  expect([read(small()).kind, read(COMMITTED).kind]).toEqual(["taken", "taken"]);
  expect(colours(COMMITTED)).toHaveLength(77);
});

/**
 * A table at the artifact's limits, and at the edges of the words that the schema refuses, is
 * taken whole.
 *
 * Scenario: the small table is read with 12 families besides the artifact's own; with a family of
 * 60 design tokens; with the plain values `initially` and `revert-layers`, which only open with a
 * CSS-wide keyword; and with a font stack of a quoted name of two words and the bare words
 * `Initially` and `inherit2`, which only open with one.
 *
 * Expected behavior:
 * - each is taken.
 */
test("a table at the artifact's limits is taken", () => {
  const stack = "'Face Two', Initially, inherit2";
  const atLimits = [
    small(families(11)),
    small({ size: family(...many(60)) }),
    small({ easing: family(["e1", "initially"], ["e2", "revert-layers"]) }),
    small(typed({ families: { ...TYPE.families, display: stack } })),
  ];

  expect(atLimits.map((source) => read(source).kind)).toEqual(["taken", "taken", "taken", "taken"]);
});

/**
 * A colour's alias is followed to its value, in each theme.
 *
 * Scenario: a component colour of the small table, which names a meaning, is resolved in both themes.
 *
 * Expected behavior:
 * - it is black in the light theme and white in the dark one;
 * - a name of no colour resolves to nothing.
 */
test("an alias comes to its value in each theme", () => {
  const found = colours(small());

  expect([resolve(found, "lamp", "light"), resolve(found, "lamp", "dark")]).toEqual([
    "#000000",
    "#ffffff",
  ]);
  expect(resolve(found, "paper", "light")).toBeUndefined();
});

/** The style of the small table, as its one group holds it. */
const STYLE = TYPE.groups[0]?.styles[0];

/**
 * Each table whose fields the schema takes, and which disagree with each other: a name given
 * twice, the families past the artifact's counts, a colour out of its layer, an alias that goes
 * nowhere or up, and a style in no face.
 */
const DISAGREEING: [string, Record<string, unknown>][] = [
  ["a name used twice", { spacing: family(["motion-reduced", "4px"]) }],
  ["a family named motion", { motion: family() }],
  ["61 design tokens in a family", { size: family(...many(61)) }],
  ["13 families besides the artifact's own", families(12)],
  [
    "a raw colour with a value for each theme",
    palette(["c", { light: "#000000", dark: "#ffffff" }, "Raw. A colour."]),
  ],
  [
    "a meaning written as one hex for both themes",
    palette(["c", { light: "#000000", dark: "#000000" }, "Meaning. A colour."]),
  ],
  ["a component written as hex", palette(["c", "#000000", "Component. A colour."])],
  ["an alias of no colour", palette(["c", "{paper}", "Meaning. A colour."])],
  [
    "a raw colour that names a raw colour",
    palette(["w", "#ffffff", "Raw. W."], ["c", "{w}", "Raw. A colour."]),
  ],
  ["a meaning that names a meaning", palette(["c", "{c}", "Meaning. Itself."])],
  [
    "a meaning that names a component",
    palette(
      ["w", "#ffffff", "Raw. W."],
      ["k", "{w}", "Component. K."],
      ["c", "{k}", "Meaning. C."],
    ),
  ],
  [
    "a component that names a component",
    palette(
      ["w", "#ffffff", "Raw. W."],
      ["k", "{w}", "Component. K."],
      ["c", "{k}", "Component. C."],
    ),
  ],
  ["a style named twice", styled({}, { ...STYLE })],
  ["a group in no face", typed({ groups: [{ ...TYPE.groups[0], family: "nope" }] })],
];

/**
 * A table whose fields disagree with each other is refused, once for each disagreement.
 *
 * Scenario: the small table is planted with each disagreement between fields that the schema
 * takes, one at a time.
 *
 * Expected behavior:
 * - each planted table is refused with exactly one fault: a colour of one value for both themes
 *   is said once, not once for each theme.
 */
test("a table whose fields disagree is refused, once for each disagreement", () => {
  const said = DISAGREEING.map(([fault, changed]) => [fault, faults(small(changed)).length]);

  expect(said).toEqual(DISAGREEING.map(([fault]) => [fault, 1]));
});
