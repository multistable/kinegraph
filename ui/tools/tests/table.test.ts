// SPDX-License-Identifier: Apache-2.0
// The table of design tokens: what the Design System artifact takes whole, and what it would drop
// or the canvas's stylesheet could not write.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import { type DesignToken, read, resolve } from "../src/table.ts";

const COMMITTED = readFileSync(
  new URL("../../design-system/foundations/tokens.json", import.meta.url),
  "utf8",
);

/** Returns a family of plain design tokens, from each name and value. */
function family(...entries: [string, unknown][]): unknown {
  return { tokens: entries.map(([name, value]) => ({ name, value, usage: "Raw. A value." })) };
}

/** Returns the family `color`, with each colour given by its name, value and usage. */
function palette(...entries: [string, unknown, string][]): Record<string, unknown> {
  const tokens = entries.map(([name, value, usage]) => ({ name, value, usage }));
  return { color: { themes: [{ id: "light" }, { id: "dark" }], tokens } };
}

/** The colours of the small table: two raw, a meaning and two components, one of a raw colour. */
const COLOURS = palette(
  ["white", "#ffffff", "Raw. White."],
  ["black", "#000000", "Raw. Black."],
  ["ink", { light: "{black}", dark: "{white}" }, "Meaning. Text."],
  ["lamp", "{ink}", "Component. A lamp."],
  ["hatch", "{black}", "Component. A hatch, where no meaning fits."],
);

/** The `type` family of the small table: one font, three faces and one style. */
const TYPE = {
  fonts: [{ family: "Face", file: "fonts/Face.ttf", weight: "400", style: "normal" }],
  families: { display: "Face, sans-serif", text: "system-ui", mono: "monospace" },
  groups: [
    {
      family: "text",
      styles: [
        { name: "body", fontSize: "14px", lineHeight: 1.4, fontWeight: 400, usage: "Text." },
      ],
    },
  ],
};

/** Returns a small table that the artifact takes whole, with the families given added or changed. */
function small(changed: Record<string, unknown> = {}): string {
  return JSON.stringify({
    name: "small",
    version: 1,
    ...COLOURS,
    type: TYPE,
    spacing: family(["space-4", "4px"]),
    duration: family(["motion-reduced", "0ms"]),
    ...changed,
  });
}

/** Returns the colours of a table that is taken, and none of one that is refused. */
function colours(source: string): readonly DesignToken[] {
  const taken = read(source);
  return taken.kind === "taken" ? taken.table.colours : [];
}

/** Returns the faults of a table that is refused, and none of one that is taken. */
function faults(source: string): readonly string[] {
  const taken = read(source);
  return taken.kind === "refused" ? taken.faults : [];
}

/** Returns families of no design token, named `f0` onwards, as many as given. */
function families(count: number): Record<string, unknown> {
  return Object.fromEntries(Array.from({ length: count }, (_, at) => [`f${at}`, family()]));
}

/** Returns as many design tokens of `1px` as given, named `n0` onwards. */
function many(count: number): [string, unknown][] {
  return Array.from({ length: count }, (_, at): [string, unknown] => [`n${at}`, "1px"]);
}

/** Returns the `type` family with its one style changed, or with a second style given. */
function styled(
  style: Record<string, unknown>,
  second?: Record<string, unknown>,
): Record<string, unknown> {
  const [group] = TYPE.groups;
  const first = { ...group?.styles[0], ...style };
  return {
    type: {
      ...TYPE,
      groups: [{ ...group, styles: second === undefined ? [first] : [first, second] }],
    },
  };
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
 * A table at the artifact's limits is taken whole.
 *
 * Scenario: the small table is read with 12 families besides the artifact's own, and with a family
 * of 60 design tokens.
 *
 * Expected behavior:
 * - both are taken.
 */
test("a table at the artifact's limits is taken", () => {
  const atLimits = [small(families(11)), small({ size: family(...many(60)) })];

  expect(atLimits.map((source) => read(source).kind)).toEqual(["taken", "taken"]);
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

/** Each design token that the artifact would drop, and each shape of a family that it does not read. */
const DROPPED: [string, Record<string, unknown>][] = [
  ["a name with a space", { spacing: family(["space 4", "4px"]) }],
  ["a name with a dot", { spacing: family(["space.4", "4px"]) }],
  ["a name used twice", { spacing: family(["motion-reduced", "4px"]) }],
  ["a var()", { spacing: family(["space-4", "var(--space-8)"]) }],
  ["a url()", { spacing: family(["space-4", "url(a.png)"]) }],
  ["a value of 201 characters", { spacing: family(["space-4", "1".repeat(201)]) }],
  ["a value of a character the artifact drops", { spacing: family(["space-4", "4px;"]) }],
  [
    "a value for each theme, in a plain family",
    { spacing: family(["space-4", { light: "4px", dark: "8px" }]) },
  ],
  ["a design token with no usage", { spacing: { tokens: [{ name: "space-4", value: "4px" }] } }],
  ["a map in place of a list", { spacing: { "space-4": "4px" } }],
  ["a family named motion", { motion: family() }],
  ["61 design tokens in a family", { size: family(...many(61)) }],
  ["13 families besides the artifact's own", families(12)],
];

/** Each colour and each part of `type` that the artifact or the stylesheet could not take. */
const UNWRITABLE: [string, Record<string, unknown>][] = [
  ["a named colour", palette(["c", "red", "Raw. A colour."])],
  [
    "a colour by color-mix()",
    palette(["c", "color-mix(in srgb, #000000, #ffffff)", "Raw. A colour."]),
  ],
  [
    "a raw colour with a value for each theme",
    palette(["c", { light: "#000000", dark: "#ffffff" }, "Raw. A colour."]),
  ],
  [
    "a meaning written as hex",
    palette(["c", { light: "#000000", dark: "#ffffff" }, "Meaning. A colour."]),
  ],
  ["a component written as hex", palette(["c", "#000000", "Component. A colour."])],
  [
    "a colour with no dark value",
    palette(["w", "#ffffff", "Raw. W."], ["c", { light: "{w}" }, "Meaning. A colour."]),
  ],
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
  ["a colour of no layer", palette(["c", "#000000", "A colour."])],
  ["the themes, dark first", { color: { themes: [{ id: "dark" }, { id: "light" }], tokens: [] } }],
  [
    "a shadow by var()",
    {
      shadow: {
        tokens: [
          {
            name: "raise",
            value: { light: "var(--x)", dark: "0 1px 0 #000000" },
            usage: "Raw. A shadow.",
          },
        ],
      },
    },
  ],
  [
    "a font with no file",
    { type: { ...TYPE, fonts: [{ family: "Face", weight: "400", style: "normal" }] } },
  ],
  [
    "a face whose font stack is no text",
    { type: { ...TYPE, families: { ...TYPE.families, mono: ["monospace"] } } },
  ],
  ["a style with no size", styled({ fontSize: undefined })],
  ["a style whose line height is a text", styled({ lineHeight: "1.4" })],
  ["a style named twice", styled({}, { ...TYPE.groups[0]?.styles[0] })],
  [
    "a face named with a dot",
    { type: { ...TYPE, families: { ...TYPE.families, "dis.play": "Face, sans-serif" } } },
  ],
  ["a style named with a dot", styled({ name: "body.x" })],
  ["a style whose letter spacing is no text", styled({ letterSpacing: 0.1 })],
  ["a group in no face", { type: { ...TYPE, groups: [{ ...TYPE.groups[0], family: "nope" }] } }],
];

/** Returns the names of the planted tables that are refused. */
function refusedOf(planted: readonly [string, Record<string, unknown>][]): string[] {
  return planted
    .filter(([, changed]) => read(small(changed)).kind === "refused")
    .map(([fault]) => fault);
}

/**
 * A design token that the artifact would drop is refused, one fault at a time.
 *
 * Scenario: the small table is planted with each name and value that the artifact would drop, and
 * each shape of a family that it does not read.
 *
 * Expected behavior:
 * - each planted table is refused.
 */
test("a design token that the artifact would drop is refused", () => {
  const refused = refusedOf(DROPPED);

  expect(refused).toEqual(DROPPED.map(([fault]) => fault));
});

/**
 * A colour or a part of `type` that the artifact or the stylesheet could not take is refused.
 *
 * Scenario: the small table is planted with each colour out of its layer, each alias that goes
 * nowhere or up, and each font, face and style that is not whole.
 *
 * Expected behavior:
 * - each planted table is refused.
 */
test("a colour or a type style that could not be written is refused", () => {
  const refused = refusedOf(UNWRITABLE);

  expect(refused).toEqual(UNWRITABLE.map(([fault]) => fault));
});

/**
 * A design token of one value for both themes is refused once, not once for each theme.
 *
 * Scenario: the small table is read with one plain value that the artifact drops, and with one raw
 * colour that is no hex.
 *
 * Expected behavior:
 * - each is refused with exactly one fault.
 */
test("a design token of one value is refused once", () => {
  const once = [
    faults(small({ spacing: family(["space-4", "var(--space-8)"]) })),
    faults(small(palette(["c", "red", "Raw. A colour."]))),
  ];

  expect(once.map((found) => found.length)).toEqual([1, 1]);
});
