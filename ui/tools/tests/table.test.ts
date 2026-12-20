// SPDX-License-Identifier: Apache-2.0
// The table of design tokens: what the Design System artifact takes whole, and the disagreements
// between its fields that the schema cannot see.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import { type DesignToken, read, resolve } from "../src/table.ts";
import { faults, family, palette, small, styled, tableOf, TYPE, typed } from "./helpers/small.ts";

const COMMITTED = readFileSync(
  new URL("../../design-system/foundations/tokens.json", import.meta.url),
  "utf8",
);

/** Returns the colours of a table that is taken, and throws where it is refused. */
function colours(source: string): readonly DesignToken[] {
  return tableOf(source).colours;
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

/** The style of the small table, as its one group holds it. */
const STYLE = TYPE.groups[0]?.styles[0];

/** A name of 64 characters, the most that a name takes. */
const LONGEST = "n".repeat(64);

/**
 * A font stack of a quoted name and of bare words that only open with a CSS-wide keyword, each
 * going on in a small letter, a digit, a capital or `-`.
 */
const STACK = "'Face Two', Initially, inherit2, InitialA, unset-x";

/**
 * Each table at a limit that the artifact or the schema sets, with the values at that limit: the
 * most and the fewest of each count, length and repeat; a value for each alternative and each
 * optional part that the schema takes; and the words that only open with one the schema refuses.
 */
const AT_LIMITS: [string, string][] = [
  [
    "12 families besides the artifact's own, beside each of its own",
    small({ ...families(11), radius: family(["r", "2px"]), shadow: family() }),
  ],
  ["a family of 60 design tokens", small({ size: family(...many(60)) })],
  [
    "a shadow whose offsets and spread are below 0, with a blur in px",
    small({ shadow: family(["raise", "-1px -2px 2px -1px #000000"]) }),
  ],
  [
    "shadows of fractions, named with a capital and with a digit first",
    small({
      shadow: family(["R2", "-0.5px -1.5px 1.5px -0.5px #000000"], ["9r", "0.5px 0 #000000"]),
    }),
  ],
  [
    "a colour named with a digit first, and a meaning named with a capital that aliases it",
    small(palette(["9c", "#000000", "Raw. A colour."], ["Ink", "{9c}", "Meaning. Text."])),
  ],
  [
    "a face named with a digit first, as a key, as a group's face and as a style's own",
    small(
      typed({
        families: { ...TYPE.families, "9f": "Face" },
        groups: [{ family: "9f", styles: [{ ...STYLE, family: "9f" }] }],
      }),
    ),
  ],
  [
    "type styles named with a capital and with a digit first, of a size in a fraction of px",
    small(styled({ name: "S9", fontSize: "12.5px" }, { ...STYLE, name: "9s" })),
  ],
  [
    "a field of `meta` keyed with each character after a small letter",
    small({ meta: { "a_B-9": "A note." } }),
  ],
  [
    "a family and a design token, each named in 64 characters",
    small({ [LONGEST]: family([LONGEST, "1px"]) }),
  ],
  [
    "names that open with a digit and with a capital and hold `_`, in a family keyed with `_`",
    small({ a_b: family(["9a_B", "1px"], ["Ab", "2px"]) }),
  ],
  [
    "plain values of 1 and 200 characters, a fraction with no whole part, words of one letter",
    small({
      size: family(["one", "0"], ["most", "1".repeat(200)], ["point", ".5px"], ["x", "x-y"]),
    }),
  ],
  [
    "a plain value below 0, and curves whose first and third numbers are 0, 1 and between",
    small({
      easing: family(
        ["below", "-1px"],
        ["inner", "cubic-bezier(0.5, -1.5, .5, -0.5)"],
        ["ends", "cubic-bezier(0, 1.5, 1, 2)"],
        ["turned", "cubic-bezier(1.0, 0, 0, 1)"],
      ),
    }),
  ],
  [
    "plain values that only open with a CSS-wide keyword",
    small({ easing: family(["e1", "initially"], ["e2", "revert-layers"]) }),
  ],
  [
    "a font stack of a quoted name of two words, and bare words that only open with one",
    small(typed({ families: { ...TYPE.families, display: STACK } })),
  ],
  [
    "fonts named in one character and in each character they take, of the weights 1 to 1000",
    small(
      typed({
        fonts: [
          { family: "F", file: "fonts/F.ttf", weight: "1 1000", style: "italic" },
          { ...TYPE.fonts[0], family: `F${"a".repeat(63)}` },
          { ...TYPE.fonts[0], family: "9 Face_x-y0", file: "fonts/9_F.x-y0.ttf" },
          { ...TYPE.fonts[0], family: "a", file: "fonts/a.ttf" },
        ],
      }),
    ),
  ],
  [
    "type styles of weights 1 and 1000, a letter spacing below 0 in px, and their own face",
    small(
      styled(
        { fontWeight: 1, letterSpacing: "-0.5px" },
        { ...STYLE, name: "heavy", family: "mono", fontWeight: 1000 },
      ),
    ),
  ],
];

/**
 * A table at a limit that the artifact or the schema sets is taken whole.
 *
 * Scenario: the small table is read with the values at each limit, one table at a time: 12 families
 * besides the artifact's own, beside each of its own; a family of 60 design tokens; a shadow whose
 * offsets and spread are below 0, with a blur in px; the shadows `R2`, whose four lengths are
 * fractions, and `9r`; the raw colour `9c` and the meaning `Ink`, which aliases it; the face `9f`,
 * as a key, as a group's face and as its style's own; the type styles `S9`, of `12.5px`, and `9s`;
 * the field of `meta` keyed `a_B-9`; a family and a design token named in 64 characters; the design
 * tokens `9a_B` and `Ab` in the family `a_b`; plain values of one character and of 200, a fraction
 * with no whole part, and a keyword of words of one letter; a plain value below 0, and the curves
 * `cubic-bezier(0.5, -1.5, .5, -0.5)`, `cubic-bezier(0, 1.5, 1, 2)` and
 * `cubic-bezier(1.0, 0, 0, 1)`, whose first and third numbers are 0, 1 and between, and whose
 * others are below 0 and past 1; the plain values `initially` and `revert-layers`, which only open
 * with a CSS-wide keyword; a font stack of a quoted name of two words and the bare words
 * `Initially`, `inherit2`, `InitialA` and `unset-x`; fonts whose family and file are of one
 * character, whose family is of 64, and the fonts `9 Face_x-y0` in `fonts/9_F.x-y0.ttf` and `a` in
 * `fonts/a.ttf`, of the weights 1 to 1000; and type styles of the weights 1 and 1000, of a letter
 * spacing below 0 in px, and of a face of their own.
 *
 * Expected behavior:
 * - each is taken.
 */
test("a table at the artifact's limits is taken", () => {
  const taken = AT_LIMITS.map(([limit, source]) => [limit, read(source).kind]);

  expect(taken).toEqual(AT_LIMITS.map(([limit]) => [limit, "taken"]));
});

/**
 * A table with no shadows, or with a family of none, is taken with none.
 *
 * Scenario: the small table, which has no family `shadow`, is read, and then with a family
 * `shadow` of no design token.
 *
 * Expected behavior:
 * - both are taken, with no shadow.
 */
test("a table with no shadows is taken with none", () => {
  const shadows = [small(), small({ shadow: family() })].map((source) => tableOf(source).shadows);

  expect(shadows).toEqual([[], []]);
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

/**
 * Each table whose fields the schema takes, and which disagree with each other: a name given
 * twice, the families past the artifact's counts, a colour out of its layer, an alias that goes
 * nowhere or up, and a style in no face, by its group's or by its own.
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
  ["a style in no face, in a group in one", styled({}, { ...STYLE, name: "own", family: "nope" })],
];

/**
 * A table whose fields disagree with each other is refused, once for each disagreement.
 *
 * Scenario: the small table is planted with each disagreement between fields that the schema
 * takes, one at a time.
 *
 * Expected behavior:
 * - each planted table is refused with exactly one fault: a colour of one value for both themes
 *   is said once, not once for each theme;
 * - each fault opens with words, or with the family that it is about, in backticks.
 */
test("a table whose fields disagree is refused, once for each disagreement", () => {
  const said = DISAGREEING.map(([fault, changed]): [string, readonly string[]] => [
    fault,
    faults(small(changed)),
  ]);

  expect(said.map(([fault, found]) => [fault, found.length])).toEqual(
    DISAGREEING.map(([fault]) => [fault, 1]),
  );
  expect(said.map(([, found]) => found[0]?.split(" ")[0])).toEqual([
    "`duration`:",
    "a",
    "`size`:",
    "13",
    ...Array.from({ length: 8 }, () => "`color`:"),
    ...Array.from({ length: 3 }, () => "`type`:"),
  ]);
});
