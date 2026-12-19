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

/** The style of the small table, as its one group holds it. */
const STYLE = TYPE.groups[0]?.styles[0];

/** Returns the small table's `type`, with its fonts, its faces or its groups changed. */
function typed(changed: Record<string, unknown>): Record<string, unknown> {
  return { type: { ...TYPE, ...changed } };
}

/**
 * Each field that the schema refuses, with the path at which it is said: a name or a value that
 * the artifact would drop, a text that the stylesheet could not write, a number out of its bounds,
 * a field that no object takes, and a list or a map in the other's place.
 */
const REFUSED_FIELDS: [string, string, Record<string, unknown>][] = [
  ["a name with a space", "spacing.tokens[0].name", { spacing: family(["space 4", "4px"]) }],
  ["a name with a dot", "spacing.tokens[0].name", { spacing: family(["space.4", "4px"]) }],
  ["a var()", "spacing.tokens[0].value", { spacing: family(["space-4", "var(--space-8)"]) }],
  ["a url()", "spacing.tokens[0].value", { spacing: family(["space-4", "url(a.png)"]) }],
  [
    "a value of 201 characters",
    "spacing.tokens[0].value",
    { spacing: family(["space-4", "1".repeat(201)]) },
  ],
  [
    "a value that ends a declaration",
    "spacing.tokens[0].value",
    { spacing: family(["space-4", "4px;"]) },
  ],
  [
    "a value for each theme, in a plain family",
    "spacing.tokens[0].value",
    { spacing: family(["space-4", { light: "4px", dark: "8px" }]) },
  ],
  [
    "a design token with no usage",
    "spacing.tokens[0].usage",
    { spacing: { tokens: [{ name: "space-4", value: "4px" }] } },
  ],
  ["a map in place of a list", "spacing.tokens", { spacing: { tokens: { "space-4": "4px" } } }],
  [
    "a design token with a field it does not take",
    "spacing.tokens[0]",
    { spacing: { tokens: [{ name: "space-4", value: "4px", usage: "A space.", unit: "px" }] } },
  ],
  ["a named colour", "color.tokens[0].value", palette(["c", "red", "Raw. A colour."])],
  [
    "a colour by color-mix()",
    "color.tokens[0].value",
    palette(["c", "color-mix(in srgb, #000000, #ffffff)", "Raw. A colour."]),
  ],
  [
    "a colour with no dark value",
    "color.tokens[1].value",
    palette(["w", "#ffffff", "Raw. W."], ["c", { light: "{w}" }, "Meaning. A colour."]),
  ],
  ["a colour of no layer", "color.tokens[0].usage", palette(["c", "#000000", "A colour."])],
  [
    "a theme that is neither light nor dark",
    "color.themes[1].id",
    { color: { themes: [{ id: "light" }, { id: "sepia" }], tokens: [] } },
  ],
  [
    "a shadow by var()",
    "shadow.tokens[0].value.light",
    { shadow: family(["raise", { light: "var(--x)", dark: "0 1px 0 #000000" }]) },
  ],
  ["`type` as a list", "type", { type: [] }],
  ["the fonts as a map", "type.fonts", typed({ fonts: {} })],
  ["the faces as a list", "type.families", typed({ families: [] })],
  ["the groups as a map", "type.groups", typed({ groups: {} })],
  [
    "a group's styles as a map",
    "type.groups[0].styles",
    typed({ groups: [{ family: "text", styles: {} }] }),
  ],
  [
    "a font with no file",
    "type.fonts[0].file",
    typed({ fonts: [{ family: "Face", weight: "400", style: "normal" }] }),
  ],
  [
    "a font's family with a quote",
    "type.fonts[0].family",
    typed({ fonts: [{ ...TYPE.fonts[0], family: "Fa'ce" }] }),
  ],
  [
    "a font's weight that ends a declaration",
    "type.fonts[0].weight",
    typed({ fonts: [{ ...TYPE.fonts[0], weight: "400; src: url(x)" }] }),
  ],
  [
    "a face whose font stack is no text",
    "type.families.text",
    typed({ families: { ...TYPE.families, text: ["system-ui"] } }),
  ],
  [
    "a font stack that ends a declaration",
    "type.families.text",
    typed({ families: { ...TYPE.families, text: "system-ui; color: red" } }),
  ],
  [
    "a font stack that closes a block",
    "type.families.text",
    typed({ families: { ...TYPE.families, text: "system-ui }" } }),
  ],
  [
    "a face named with a dot",
    "type.families.dis.play",
    typed({ families: { ...TYPE.families, "dis.play": "Face, sans-serif" } }),
  ],
  ["a style with no size", "type.groups[0].styles[0].fontSize", styled({ fontSize: undefined })],
  [
    "a size that ends a declaration",
    "type.groups[0].styles[0].fontSize",
    styled({ fontSize: "14px; color: red" }),
  ],
  ["a size below the floor", "type.groups[0].styles[0].fontSize", styled({ fontSize: "10px" })],
  [
    "a line height that is a text",
    "type.groups[0].styles[0].lineHeight",
    styled({ lineHeight: "1.4" }),
  ],
  ["a line height below 0", "type.groups[0].styles[0].lineHeight", styled({ lineHeight: -1 })],
  ["a weight of 0", "type.groups[0].styles[0].fontWeight", styled({ fontWeight: 0 })],
  ["a style named with a dot", "type.groups[0].styles[0].name", styled({ name: "body.x" })],
  ["a style's face that is no text", "type.groups[0].styles[0].family", styled({ family: 3 })],
  [
    "a letter spacing that is no text",
    "type.groups[0].styles[0].letterSpacing",
    styled({ letterSpacing: 0.1 }),
  ],
  [
    "a letter spacing that ends a declaration",
    "type.groups[0].styles[0].letterSpacing",
    styled({ letterSpacing: "14px; color: red" }),
  ],
  ["a style with a field it does not take", "type.groups[0].styles[0]", styled({ color: "red" })],
];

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

/** Returns the path at which each fault of a refused table is said. */
function paths(source: string): string[] {
  return faults(source).map((fault) => fault.split("`")[1] ?? "");
}

/**
 * A field that the schema refuses is said once, at its path, and nothing else is said of the table.
 *
 * Scenario: the small table is planted with each field that the schema refuses, one at a time;
 * among them a face whose font stack is no text, which the small table's one style is in.
 *
 * Expected behavior:
 * - each planted table is refused with one fault, said at the planted field's path;
 * - the style in the refused face is not said again, since the checks between fields wait for a
 *   table that the schema took.
 */
test("a field that the schema refuses is said once, at its path", () => {
  const said = REFUSED_FIELDS.map(([fault, , changed]) => [fault, paths(small(changed))]);

  expect(said).toEqual(REFUSED_FIELDS.map(([fault, path]) => [fault, [path]]));
});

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
