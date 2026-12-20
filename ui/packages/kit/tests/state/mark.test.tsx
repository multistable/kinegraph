// SPDX-License-Identifier: Apache-2.0
// A mark as HTML: each shape as the boards of the system canvas draw it, at each size, in its tone.
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";

import { Mark, type Shape, SHAPES, type Size, type Tone } from "../../src/state/index.ts";

/** Each shape's lines and fills, as the boards of the system canvas write them. */
const DRAWN: Readonly<Record<Shape, string>> = {
  hollow: '<rect class="s" x="2" y="2" width="12" height="12"/>',
  "half-lit":
    '<rect class="s" x="2" y="2" width="12" height="12"/><rect class="n" x="2" y="2" width="6" height="12"/>',
  solid: '<rect class="f" x="2" y="2" width="12" height="12"/>',
  "cross-cut":
    '<rect class="f" x="2" y="2" width="12" height="12"/><path class="c" d="M5 5 L11 11 M11 5 L5 11"/>',
  "one-bar": '<rect class="s" x="2" y="2" width="12" height="12"/><path class="s" d="M5 8 L11 8"/>',
  "two-bars":
    '<rect class="s" x="2" y="2" width="12" height="12"/><path class="s" d="M5 6 L11 6 M5 10 L11 10"/>',
  "clock-hand":
    '<rect class="s" x="2" y="2" width="12" height="12"/><path class="s" d="M8 4.5 L8 8 L11 9.5"/>',
  dashed: '<rect class="s dash" x="2" y="2" width="12" height="12"/>',
  struck: '<rect class="s" x="2" y="2" width="12" height="12"/><path class="s" d="M3 13 L13 3"/>',
  "arrow-out":
    '<rect class="s" x="1.5" y="3.5" width="9" height="9"/><path class="t" d="M10 8 L15 8 M12.5 5.5 L15 8 L12.5 10.5"/>',
  hourglass: '<path class="t" d="M3 2 L13 2 L8 8 L13 14 L3 14 L8 8 Z"/>',
  "square-in-square":
    '<rect class="t" x="1.5" y="1.5" width="13" height="13"/><rect class="n" x="5" y="5" width="6" height="6"/>',
  diamond: '<path class="d" d="M8 1.2 L14.8 8 L8 14.8 L1.2 8 Z"/>',
  "barred-diamond":
    '<path class="d" d="M8 1.2 L14.8 8 L8 14.8 L1.2 8 Z"/><path class="b" d="M4.8 8 L11.2 8"/>',
  "double-bar":
    '<rect class="s" x="2" y="2" width="12" height="12"/><path class="t" d="M5.5 4 L5.5 12 M8.5 4 L8.5 12"/>',
  "inset-filled": '<rect class="n" x="3" y="3" width="10" height="10"/>',
  "inset-bar":
    '<rect class="s" x="3" y="3" width="10" height="10"/><path class="s" d="M5.5 8 L10.5 8"/>',
  "inset-cross":
    '<rect class="n" x="3" y="3" width="10" height="10"/><path class="c" d="M5.5 5.5 L10.5 10.5 M10.5 5.5 L5.5 10.5"/>',
};

/** Returns a mark as HTML, each of its lines and fills closed as a board closes them. */
function html(shape: Shape, tone: Tone, size?: Size): string {
  const mark =
    size === undefined ? (
      <Mark shape={shape} tone={tone} />
    ) : (
      <Mark shape={shape} tone={tone} size={size} />
    );
  return renderToStaticMarkup(mark).replaceAll(/><\/(?:rect|path)>/gu, "/>");
}

/**
 * Every shape is drawn as the system canvas draws it, and no two alike.
 *
 * Scenario: each shape is drawn in the tone `quiet`, and what stands inside its box is read.
 *
 * Expected behavior:
 * - each shape's lines and fills are those that the boards write for it;
 * - no two shapes have the same.
 */
test("every shape is drawn as the system canvas draws it", () => {
  const inside = SHAPES.map((shape) =>
    html(shape, "quiet").replaceAll(/^<svg[^>]*>|<\/svg>$/gu, ""),
  );

  expect(inside).toEqual(SHAPES.map((shape) => DRAWN[shape]));
  expect(new Set(inside).size).toBe(SHAPES.length);
});

/** Returns a hollow mark's opening tag, in the tone `person`, at a size or at none. */
function opening(size?: Size): string {
  const mark = html("hollow", "person", size);
  return mark.slice(0, mark.indexOf(">") + 1);
}

/**
 * A mark is drawn in its tone, at its size, in a box of 16, hidden from assistive technology.
 *
 * Scenario: a hollow mark is drawn in the tone `person` with no size, then at each of the three.
 *
 * Expected behavior:
 * - with no size it is the regular mark, as with `regular`;
 * - `small` and `tiny` add their modifier after the tone;
 * - each is hidden from assistive technology, in the box `0 0 16 16`.
 */
test("a mark is drawn in its tone and at its size, hidden from assistive technology", () => {
  expect([opening(), opening("regular"), opening("small"), opening("tiny")]).toEqual([
    '<svg class="k-mark k-tone-person" viewBox="0 0 16 16" aria-hidden="true">',
    '<svg class="k-mark k-tone-person" viewBox="0 0 16 16" aria-hidden="true">',
    '<svg class="k-mark k-tone-person k-mark--small" viewBox="0 0 16 16" aria-hidden="true">',
    '<svg class="k-mark k-tone-person k-mark--tiny" viewBox="0 0 16 16" aria-hidden="true">',
  ]);
});
