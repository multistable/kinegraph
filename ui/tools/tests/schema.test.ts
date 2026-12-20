// SPDX-License-Identifier: Apache-2.0
// The schema of the table of design tokens: each field that it refuses, said once, at its path.
import { expect, test } from "vitest";

import { faults, family, palette, small, styled, THEMED, TYPE, typed } from "./helpers/small.ts";

/** Returns a planted table, and the path at which its one fault is said. */
function at(path: string, changed: Record<string, unknown>): [string, string] {
  return [path, small(changed)];
}

/**
 * Returns an object of one field, by the name given: `__proto__` too, which an object literal
 * would take for its prototype.
 */
function own(name: string, value: unknown): Record<string, unknown> {
  return Object.fromEntries([[name, value]]);
}

/** Returns a table whose one plain design token has the name given, or the value given. */
const named = (name: string) => at("spacing.tokens[0].name", { spacing: family([name, "4px"]) });
const plain = (value: unknown) => at("spacing.tokens[0].value", { spacing: family(["s", value]) });

/** Returns a table with one shadow of the value given, or one raw colour of the value given. */
const shadowed = (value: unknown) => at("shadow.tokens[0].value", { shadow: family(["r", value]) });
const coloured = (value: unknown) =>
  at("color.tokens[0].value", palette(["c", value, "Raw. A colour."]));

/** Returns a table whose font, style, group or face `text` has the field given changed. */
const font = (field: string, value: unknown) =>
  at(`type.fonts[0].${field}`, typed({ fonts: [{ ...TYPE.fonts[0], [field]: value }] }));
const style = (field: string, value: unknown) =>
  at(`type.groups[0].styles[0].${field}`, styled({ [field]: value }));
const group = (field: string, value: unknown) =>
  at(`type.groups[0].${field}`, typed({ groups: [{ ...TYPE.groups[0], [field]: value }] }));
const stack = (value: unknown) =>
  at("type.families.text", typed({ families: { ...TYPE.families, text: value } }));

/** A shadow and a colour that the schema takes, which a plant gives a field more or less. */
const SHADOW = { name: "r", value: "0 3px 0 #000000", usage: "A raise." };
const COLOUR = { name: "c", value: "#000000", usage: "Raw. A colour." };
const LONG = "n".repeat(65);

/** A planted field: what is planted, the path at which it is said, and the planted table. */
type Planted = [string, string, string];

/**
 * Each field that the schema refuses, with the path at which it is said: for each judgment of the
 * schema, a field past it. Each pattern is planted past each of its ends, a character outside its
 * class and a text one longer than it takes, each repeat past each end that a planted value can
 * pass, each bound one past, each choice with one outside it, and each closed object with a field
 * that it does not take.
 */
const REFUSED_FIELDS: Planted[] = [
  ["a list in place of the table", "tokens.json", "[]"],
  ["a name that is no text", ...at("name", { name: 1 })],
  ["a version that is no number", ...at("version", { version: "1" })],
  ["`meta` as a list", ...at("meta", { meta: [] })],
  ["a field of `meta` that is no text", ...at("meta.source", { meta: { source: 1 } })],
  [
    "a field of `meta` named in one character, that is no text",
    ...at("meta.a", { meta: { a: 1 } }),
  ],
  ["a field of `meta` named `__proto__`", ...at("meta.__proto__", { meta: own("__proto__", "") })],
  ["a field of `meta` named in upper case", ...at("meta.Source", { meta: { Source: "A note." } })],
  ["a field of `meta` keyed with nothing", ...at('meta[""]', { meta: { "": "A note." } })],
  ["a field that is no family", ...at("notes", { notes: "A note." })],
  ["a family named `__proto__`", ...at("__proto__", own("__proto__", family()))],
  ["a family named in upper case", ...at("Spacing", { Spacing: family() })],
  ["a family named with a dot", ...at('["spa.cing"]', { "spa.cing": family() })],
  ["a family named in 65 characters", ...at(LONG, { [LONG]: family() })],
  [
    "a family with a field it does not take",
    ...at("spacing", { spacing: { tokens: [], unit: 1 } }),
  ],
  ["a family with no list", ...at("spacing.tokens", { spacing: {} })],
  ["a map in place of a list", ...at("spacing.tokens", { spacing: { tokens: { s: "4px" } } })],
  [
    "a design token with a field it does not take",
    ...at("spacing.tokens[0]", {
      spacing: { tokens: [{ ...SHADOW, value: "4px", unit: "px" }] },
    }),
  ],
  [
    "a design token with no usage",
    ...at("spacing.tokens[0].usage", { spacing: { tokens: [{ name: "s", value: "4px" }] } }),
  ],
  ["a name with a space", ...named("space 4")],
  ["a name with a dot", ...named("space.4")],
  ["a name that opens with `-`", ...named("-space")],
  ["a name of 65 characters", ...named(LONG)],
  ["a var()", ...plain("var(--space-8)")],
  ["a url()", ...plain("url(a.png)")],
  ["a VAR() in upper case", ...plain("VAR(--quick)")],
  ["a URL() in upper case", ...plain("URL(x.png)")],
  ["a bracket left open", ...plain("4px (")],
  ["a calc() left open", ...plain("calc(4px + 2px")],
  ["a bracket closed alone", ...plain("4px)")],
  ["a function that the grammar does not name", ...plain("calc(4px + 2px)")],
  ["a value of 201 characters", ...plain("1".repeat(201))],
  ["a value that ends a declaration", ...plain("4px;")],
  [
    "a value that ends a declaration, in a family keyed with each character said after a dot",
    ...at("a_B-9.tokens[0].value", { "a_B-9": family(["s", "4px;"]) }),
  ],
  ["a value for each theme, in a plain family", ...plain({ light: "4px", dark: "8px" })],
  ["a unit outside the list", ...plain("4rem")],
  ["a unit in upper case", ...plain("4PX")],
  ["a number with a plus sign", ...plain("+4px")],
  ["a number with a dot and no fraction", ...plain("4.px")],
  ["a number of no digits", ...plain("-")],
  ["a dot alone", ...plain(".")],
  ["a number with two fractions", ...plain("1.5.5")],
  ["a number with two signs", ...plain("--1")],
  ["a number with two units", ...plain("1pxpx")],
  ["two values", ...plain("4px 8px")],
  ["a hex colour in a plain family", ...plain("#000000")],
  ["a keyword in upper case", ...plain("LINEAR")],
  ["a keyword with `_`", ...plain("ease_in")],
  ["a keyword that opens with `-`", ...plain("-ease")],
  ["a keyword that ends with `-`", ...plain("ease-")],
  ["a curve of three numbers", ...plain("cubic-bezier(0, 0, 1)")],
  ["a curve of five numbers", ...plain("cubic-bezier(0, 0, 0.38, 1, 1)")],
  ["a curve in upper case", ...plain("CUBIC-BEZIER(0, 0, 0.38, 1)")],
  ["a curve of a keyword", ...plain("cubic-bezier(0, 0, a, 1)")],
  ["a curve with no space after its commas", ...plain("cubic-bezier(0,0,0.38,1)")],
  ["a curve left open", ...plain("cubic-bezier(0, 0, 0.38, 1")],
  ["a curve whose first number is below 0", ...plain("cubic-bezier(-0.5, 0, 0.38, 1)")],
  ["a curve whose first number is past 1", ...plain("cubic-bezier(1.5, 0, 0.38, 1)")],
  ["a curve whose first number is 1.01", ...plain("cubic-bezier(1.01, 0, 0.38, 1)")],
  ["a curve whose first number is 0 and a dot", ...plain("cubic-bezier(0., 0, 0.38, 1)")],
  ["a curve whose first number is a dot alone", ...plain("cubic-bezier(., 0, 0.38, 1)")],
  ["a curve whose first number is 1 and a dot", ...plain("cubic-bezier(1., 0, 0.38, 1)")],
  ["a curve whose first number has two fractions", ...plain("cubic-bezier(0.5.5, 0, 0.38, 1)")],
  [
    "a curve whose first number is 1 with two fractions",
    ...plain("cubic-bezier(1.0.0, 0, 0.38, 1)"),
  ],
  ["a curve whose third number is below 0", ...plain("cubic-bezier(0, 0, -0.5, 1)")],
  ["a curve whose third number is past 1", ...plain("cubic-bezier(0, 0, 1.5, 1)")],
  ["a curve whose third number is 1.01", ...plain("cubic-bezier(0, 0, 1.01, 1)")],
  ["a keyword that opens a bracket", ...plain("ease(")],
  ["the CSS-wide keyword `initial`", ...plain("initial")],
  ["the CSS-wide keyword `inherit`", ...plain("inherit")],
  ["the CSS-wide keyword `unset`", ...plain("unset")],
  ["the CSS-wide keyword `revert`", ...plain("revert")],
  ["the CSS-wide keyword `revert-layer`", ...plain("revert-layer")],
  [
    "a shadow by var()",
    "shadow.tokens[0].value.light",
    small({ shadow: family(["r", { light: "var(--x)", dark: "0 1px 0 #000000" }]) }),
  ],
  ["a shadow's colour function left open", ...shadowed("0 1px rgb(0")],
  ["a shadow of one length", ...shadowed("0 #000000")],
  ["a shadow of five lengths", ...shadowed("0 0 0 0 0 #000000")],
  ["a shadow's length with no unit", ...shadowed("0 3 0 #000000")],
  ["a shadow's length in em", ...shadowed("0 3em 0 #000000")],
  ["a shadow's colour in upper case", ...shadowed("0 3px 0 #FFFFFF")],
  ["a shadow's colour by its name", ...shadowed("0 3px 0 black")],
  ["a shadow with no colour", ...shadowed("0 3px 0")],
  ["a shadow inset", ...shadowed("inset 0 3px 0 #000000")],
  ["a shadow's blur below 0", ...shadowed("0 3px -2px #000000")],
  [
    "a value for each theme and a third",
    ...shadowed({ light: SHADOW.value, dark: SHADOW.value, dim: SHADOW.value }),
  ],
  [
    "a shadow with a field it does not take",
    ...at("shadow.tokens[0]", { shadow: { tokens: [{ ...SHADOW, depth: 3 }] } }),
  ],
  [
    "a shadow named with a dot",
    ...at("shadow.tokens[0].name", { shadow: family(["r.s", "0 0 #000000"]) }),
  ],
  [
    "a shadow named with a space",
    ...at("shadow.tokens[0].name", { shadow: family(["r s", "0 0 #000000"]) }),
  ],
  [
    "a shadow's usage that is no text",
    ...at("shadow.tokens[0].usage", { shadow: { tokens: [{ ...SHADOW, usage: 1 }] } }),
  ],
  ["a named colour", ...coloured("red")],
  ["a colour by color-mix()", ...coloured("color-mix(in srgb, #000000, #ffffff)")],
  ["a hex colour in upper case", ...coloured("#FFFFFF")],
  ["a hex colour of seven digits", ...coloured("#0000000")],
  ["a hex colour of three digits", ...coloured("#000")],
  ["a hex colour of five digits", ...coloured("#00000")],
  ["an alias of a name with a dot", ...coloured("{a.b}")],
  ["an alias of a name that opens with `-`", ...coloured("{-c}")],
  ["an alias of a name of 65 characters", ...coloured(`{${LONG}}`)],
  [
    "a colour with no dark value",
    "color.tokens[1].value",
    small(palette(["w", "#ffffff", "Raw. W."], ["c", { light: "{w}" }, "Meaning. A colour."])),
  ],
  ["a colour of no layer", ...at("color.tokens[0].usage", palette(["c", "#000000", "A colour."]))],
  [
    "a colour whose layer runs on",
    ...at("color.tokens[0].usage", palette(["c", "#000000", "Rawx. A colour."])),
  ],
  ["a colour named with a dot", ...at("color.tokens[0].name", palette(["c.d", "#000000", "Raw."]))],
  [
    "a colour named with a space",
    ...at("color.tokens[0].name", palette(["c d", "#000000", "Raw."])),
  ],
  [
    "a colour with a field it does not take",
    ...at("color.tokens[0]", { color: { themes: THEMED, tokens: [{ ...COLOUR, alpha: 1 }] } }),
  ],
  [
    "`color` with a field it does not take",
    ...at("color", { color: { themes: THEMED, tokens: [], mode: 1 } }),
  ],
  ["`color` as a list", ...at("color", { color: [] })],
  ["the colours as a map", ...at("color.tokens", { color: { themes: THEMED, tokens: {} } })],
  [
    "a theme that is neither light nor dark",
    ...at("color.themes[1].id", {
      color: { themes: [{ id: "light" }, { id: "sepia" }], tokens: [] },
    }),
  ],
  [
    "three themes",
    ...at("color.themes", { color: { themes: [...THEMED, { id: "dark" }], tokens: [] } }),
  ],
  [
    "a theme with a field it does not take",
    ...at("color.themes[0]", {
      color: { themes: [{ id: "light", mode: 1 }, THEMED[1]], tokens: [] },
    }),
  ],
  [
    "a theme's name that is no text",
    ...at("color.themes[0].name", {
      color: { themes: [{ id: "light", name: 1 }, THEMED[1]], tokens: [] },
    }),
  ],
  ["`type` as a list", ...at("type", { type: [] })],
  ["`type` with a field it does not take", ...at("type", typed({ scale: 1 }))],
  ["the fonts as a map", ...at("type.fonts", typed({ fonts: {} }))],
  ["the faces as a list", ...at("type.families", typed({ families: [] }))],
  ["the groups as a map", ...at("type.groups", typed({ groups: {} }))],
  [
    "a font with a field it does not take",
    ...at("type.fonts[0]", typed({ fonts: [{ ...TYPE.fonts[0], display: "swap" }] })),
  ],
  [
    "a font with no file",
    ...at("type.fonts[0].file", typed({ fonts: [{ ...TYPE.fonts[0], file: undefined }] })),
  ],
  ["a font's family with a quote", ...font("family", "Fa'ce")],
  ["a font's family that opens with a space", ...font("family", " Face")],
  ["a font's family of 65 characters", ...font("family", LONG)],
  ["a font's file with a quote", ...font("file", "fonts/Fa'ce.ttf")],
  ["a font's file outside `fonts/`", ...font("file", "Face.ttf")],
  ["a font's file that is not TrueType", ...font("file", "fonts/Face.woff2")],
  ["a font's file that opens with a dot", ...font("file", "fonts/.Face.ttf")],
  ["a font's file that climbs out of `fonts/`", ...font("file", "fonts/a/../../Face.ttf")],
  ["a font's weight that ends a declaration", ...font("weight", "400; src: url(x)")],
  ["a font's weight of 0", ...font("weight", "0")],
  ["a font's weight of 1001", ...font("weight", "1001")],
  ["a font's range past 1000", ...font("weight", "100 1001")],
  ["a font's range of three", ...font("weight", "100 400 900")],
  ["a font's style outside the two", ...font("style", "oblique")],
  ["a face whose font stack is no text", ...stack(["system-ui"])],
  ["a font stack that ends a declaration", ...stack("system-ui; color: red")],
  ["a font stack that closes a block", ...stack("system-ui }")],
  ["a font stack with a quote left open", ...stack("'Face, sans-serif")],
  ["a font stack in double quotes", ...stack('"Face", sans-serif')],
  ["a font stack that ends with a comma", ...stack("Face,")],
  ["a font stack with no space after a comma", ...stack("Face,sans-serif")],
  ["an empty font stack", ...stack("")],
  ["a font stack's family of 65 characters", ...stack(`'${LONG}', sans-serif`)],
  ["a font stack's word that opens with a digit", ...stack("612B, sans-serif")],
  ["a font stack's word `initial`", ...stack("Face, initial")],
  ["a font stack's word `inherit`", ...stack("Face, inherit")],
  ["a font stack's word `unset`", ...stack("Face, unset")],
  ["a font stack's word `revert`", ...stack("Face, revert")],
  ["a font stack's word `revert-layer`", ...stack("Face, revert-layer")],
  ["a font stack's word `default`", ...stack("Face, default")],
  ["a font stack's word `INHERIT`, in upper case", ...stack("Face, INHERIT")],
  [
    "a bare name of two words that opens with a generic family",
    ...stack("Serif Gothic, monospace"),
  ],
  ["a bare name of two words", ...stack("Face Two, sans-serif")],
  [
    "a face named with a dot",
    ...at('type.families["dis.play"]', typed({ families: { ...TYPE.families, "dis.play": "x" } })),
  ],
  [
    "a face named with a space",
    ...at('type.families["dis play"]', typed({ families: { ...TYPE.families, "dis play": "x" } })),
  ],
  [
    "a face named `__proto__`",
    ...at(
      "type.families.__proto__",
      typed({ families: { ...TYPE.families, ...own("__proto__", "x") } }),
    ),
  ],
  ["a group's styles as a map", ...group("styles", {})],
  [
    "a group with a field it does not take",
    ...at("type.groups[0]", typed({ groups: [{ ...TYPE.groups[0], colour: 1 }] })),
  ],
  ["a group's name that is no text", ...group("name", 1)],
  ["a group's face named with a dot", ...group("family", "te.xt")],
  ["a group's face named with a space", ...group("family", "te xt")],
  [
    "a style with no size",
    ...at("type.groups[0].styles[0].fontSize", styled({ fontSize: undefined })),
  ],
  ["a size that ends a declaration", ...style("fontSize", "14px; color: red")],
  ["a size below the floor", ...style("fontSize", "10.9px")],
  ["a size in em", ...style("fontSize", "14em")],
  ["a size with a dot and no fraction", ...style("fontSize", "14.px")],
  ["a line height that is a text", ...style("lineHeight", "1.4")],
  ["a line height below 0", ...style("lineHeight", -1)],
  ["a line height of 0", ...style("lineHeight", 0)],
  ["a weight of 0", ...style("fontWeight", 0)],
  ["a weight of 1001", ...style("fontWeight", 1001)],
  ["a weight that is a text", ...style("fontWeight", "400")],
  ["a style named with a dot", ...style("name", "body.x")],
  ["a style named with a space", ...style("name", "body x")],
  ["a style's face that is no text", ...style("family", 3)],
  ["a style's face named with a dot", ...style("family", "te.xt")],
  ["a style's face named with a space", ...style("family", "te xt")],
  ["a letter spacing that is no text", ...style("letterSpacing", 0.1)],
  ["a letter spacing that ends a declaration", ...style("letterSpacing", "14px; color: red")],
  ["a letter spacing in rem", ...style("letterSpacing", "0.1rem")],
  ["a letter spacing in %", ...style("letterSpacing", "10%")],
  ["a letter spacing with a plus sign", ...style("letterSpacing", "+0.1em")],
  ["a style's usage that is no text", ...style("usage", 1)],
  [
    "a style with a field it does not take",
    ...at("type.groups[0].styles[0]", styled({ color: "red" })),
  ],
];

/** Returns the path at which each fault of a refused table is said. */
function paths(source: string): string[] {
  return faults(source).map((fault) => fault.split("`")[1] ?? "");
}

/**
 * A field that the schema refuses is said once, at its path, and nothing else is said of the table.
 *
 * Scenario: the small table is planted, one at a time, with a field past each judgment of the
 * schema: each pattern past each of its ends, each bound one past, each choice with one outside it,
 * each closed object with a field it does not take, and each map with a key `__proto__`; among
 * them a face whose font stack is no text, which the small table's one style is in.
 *
 * Expected behavior:
 * - each planted table is refused with one fault, said at the planted field's path;
 * - the style in the refused face is not said again, since the checks between fields wait for a
 *   table that the schema took.
 */
test("a field that the schema refuses is said once, at its path", () => {
  const said = REFUSED_FIELDS.map(([fault, , source]) => [fault, paths(source)]);

  expect(said).toEqual(REFUSED_FIELDS.map(([fault, path]) => [fault, [path]]));
});

/**
 * A table with a key and fields that the schema refuses is said whole, each of them once.
 *
 * Scenario: the small table is planted at once with a family named in upper case, a colour by its
 * name and a duration that ends a declaration.
 *
 * Expected behavior:
 * - the table is refused with three faults, one at each planted path, the key's first.
 */
test("a key and fields that the schema refuses are each said", () => {
  const colour = palette(["c", "red", "Raw. A colour."]);
  const source = small({ Spacing: family(), ...colour, duration: family(["d", "4px;"]) });

  expect(paths(source)).toEqual(["Spacing", "color.tokens[0].value", "duration.tokens[0].value"]);
});
