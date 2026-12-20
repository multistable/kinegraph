// SPDX-License-Identifier: Apache-2.0
// The Design System artifact's cover, read by the parsers that the check `boards` reads a board
// with: parse5 reads its elements, postcss and the selector parser its own styles, and the parsers
// of `@csstools` each value.
import { readFileSync } from "node:fs";

import { parse as parseHtml } from "parse5";
import { parse as parseCss } from "postcss";
import { expect, test } from "vitest";

import { TAGLINE, TITLE } from "../src/artifact.ts";
import { classList, elements, namesOf, nodeText } from "../src/boards.ts";
import { cover } from "../src/cover.ts";
import { calls, keyword, nameOf, reads, significant, valuesOf } from "../src/values.ts";
import { ROOT } from "./helpers/repository.ts";

/** The canvas's design tokens, which the cover reads alone. */
const TOKENS = new URL("ui/design-system/canvas/kit/tokens.css", ROOT);
const COVER = cover(TITLE, TAGLINE);
/** The cover's elements, as parse5 reads them. */
const DRAWN = elements(parseHtml(COVER));
/** The CSS of the cover's own `<style>`. */
const STYLED = DRAWN.filter(({ tagName }) => tagName === "style")
  .map((style) => nodeText(style))
  .join("\n");
/** What the cover's drawing paints with: its fills, strokes and radii. */
const PAINT = new Set(["fill", "stroke", "stroke-width", "rx", "ry"]);

/** Returns each declaration of the cover's own `<style>`, as postcss reads it. */
function declarations(): { prop: string; value: string }[] {
  const found: { prop: string; value: string }[] = [];
  parseCss(STYLED).walkDecls(({ prop, value }) => {
    found.push({ prop, value });
  });
  return found;
}

/** Whether a value is one `var()`, or `none`. */
function bound(value: string): boolean {
  const [only, ...more] = significant(valuesOf(value));
  return more.length === 0 && (calls(only, "var") || keyword(only) === "none");
}

/**
 * The cover names only design tokens that `tokens.css` declares, and classes that it defines.
 *
 * Scenario: the cover's first line, its elements, and the `var()`s and classes of its own styles
 * are read, against `tokens.css`, by parse5, postcss and the parsers of `@csstools`.
 *
 * Expected behavior:
 * - its first line tells the artifact's page its height;
 * - no element sets a theme, which the artifact's page sets;
 * - no variable that its styles read is undeclared, and no class that an element names is
 *   undefined; its styles read 14 design tokens, and its elements name 29 classes.
 */
test("the cover names only design tokens and classes that are defined", () => {
  const declared = namesOf(readFileSync(TOKENS, "utf8")).declared;
  const defined = namesOf(STYLED).classes;

  const read = declarations().flatMap(({ value }) =>
    reads(valuesOf(value)).map((call) => nameOf(call)),
  );
  const named = DRAWN.flatMap((element) => classList(element));

  expect(COVER.split("\n", 1)).toEqual(["<!-- @dsCard height=288 -->"]);
  expect(DRAWN.flatMap(({ attrs }) => attrs.filter(({ name }) => name === "data-theme"))).toEqual(
    [],
  );
  expect(read.filter((name) => !declared.has(name))).toEqual([]);
  expect(named.filter((name) => !defined.has(name))).toEqual([]);
  expect([new Set(read).size, named.length]).toEqual([14, 29]);
});

/**
 * No element of the cover holds an attribute named `fill`, `stroke`, `stroke-width`, `rx` or `ry`,
 * and each of those that its own styles set is bound to a design token, or is `none`.
 *
 * Scenario: the cover's elements are read for attributes of those names, and its own styles for
 * each property of those names that is neither a design token nor `none`.
 *
 * Expected behavior:
 * - no element holds an attribute of those names;
 * - each of the 12 properties of those names in its styles is one `var()`, or `none`.
 */
test("no element of the cover holds a paint attribute, and its styles bind each paint, or set none", () => {
  const written = DRAWN.flatMap(({ attrs }) => attrs.filter(({ name }) => PAINT.has(name)));
  const styled = declarations().filter(({ prop }) => PAINT.has(prop));

  expect(written).toEqual([]);
  expect(styled.filter(({ value }) => !bound(value))).toEqual([]);
  expect(styled).toHaveLength(12);
});
