// SPDX-License-Identifier: Apache-2.0
// The table of design tokens: what the Design System artifact takes whole, and what it would drop.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import { read, resolve, type Token } from "../src/table.ts";

const COMMITTED = readFileSync(
  new URL("../../design-system/foundations/tokens.json", import.meta.url),
  "utf8",
);

/** Returns a family of plain design tokens, from each name and value. */
function tokens(...entries: [string, unknown][]): unknown {
  return { tokens: entries.map(([name, value]) => ({ name, value, usage: "Raw. A value." })) };
}

/** Returns a small table that the artifact takes whole, with the families given added or changed. */
function small(changed: Record<string, unknown> = {}): string {
  return JSON.stringify({
    name: "small",
    version: 1,
    color: {
      themes: [{ id: "light" }, { id: "dark" }],
      tokens: [
        { name: "white", value: "#ffffff", usage: "Raw. White." },
        { name: "black", value: "#000000", usage: "Raw. Black." },
        { name: "ink", value: { light: "{black}", dark: "{white}" }, usage: "Meaning. Text." },
        { name: "lamp", value: "{ink}", usage: "Component. A lamp." },
      ],
    },
    type: { fonts: [], families: { text: "system-ui" }, groups: [] },
    spacing: tokens(["space-4", "4px"]),
    duration: tokens(["motion-reduced", "0ms"]),
    ...changed,
  });
}

/** Returns the colours of a table that is taken, and none of one that is refused. */
function colours(source: string): readonly Token[] {
  const taken = read(source);
  return taken.kind === "taken" ? taken.table.colours : [];
}

/** Returns the family `spacing` with one design token. */
function spacing(name: string, value: unknown): Record<string, unknown> {
  return { spacing: tokens([name, value]) };
}

/** Returns the family `color` with one colour, of the usage given. */
function colour(value: unknown, usage = "Raw. A colour."): Record<string, unknown> {
  return {
    color: { themes: [{ id: "light" }, { id: "dark" }], tokens: [{ name: "c", value, usage }] },
  };
}

/** Returns the families given, each holding nothing. */
function families(count: number): Record<string, unknown> {
  return Object.fromEntries(Array.from({ length: count }, (_, at) => [`f${at}`, tokens()]));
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
 * A table that the artifact would not take whole is refused, one fault at a time.
 *
 * Scenario: the small table is planted with each design token that the artifact would drop, and
 * each shape that it does not read.
 *
 * Expected behavior:
 * - each planted table is refused.
 */
test("a design token that the artifact would drop is refused", () => {
  const many = Array.from({ length: 61 }, (_, at): [string, unknown] => [`n${at}`, "1px"]);
  const planted: [string, Record<string, unknown>][] = [
    ["a name with a space", spacing("space 4", "4px")],
    ["a name used twice", spacing("motion-reduced", "4px")],
    ["a var()", spacing("space-4", "var(--space-8)")],
    ["a url()", spacing("space-4", "url(a.png)")],
    ["a value of 201 characters", spacing("space-4", "1".repeat(201))],
    ["a value of a character the artifact drops", spacing("space-4", "4px;")],
    ["a map in place of a list", { spacing: { "space-4": "4px" } }],
    ["a family named motion", { motion: tokens() }],
    ["61 design tokens in a family", { size: tokens(...many) }],
    ["13 families besides the artifact's own", families(13)],
    ["a named colour", colour("red")],
    ["a colour by color-mix()", colour("color-mix(in srgb, #000000, #ffffff)")],
    ["an alias of no colour", colour("{paper}", "Meaning. A colour.")],
    ["a meaning that names a meaning", colour("{c}", "Meaning. Itself.")],
    ["a colour of no layer", colour("#000000", "A colour.")],
    [
      "the themes, dark first",
      { color: { themes: [{ id: "dark" }, { id: "light" }], tokens: [] } },
    ],
  ];

  const refused = planted.filter(([, changed]) => read(small(changed)).kind === "refused");

  expect(refused.map(([fault]) => fault)).toEqual(planted.map(([fault]) => fault));
});
