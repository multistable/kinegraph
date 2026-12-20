// SPDX-License-Identifier: Apache-2.0
// The handbook as HTML, read sheet by sheet against the list of the kit's parts that the design
// system gives: it shows every part in both themes, but the headings that a later change owes.
import parts from "kinegraph-design-system/parts.json" with { type: "json" };
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";

import { Handbook } from "../../src/handbook/handbook.tsx";
import { Mark, SHAPES, TONES } from "../../src/state/index.ts";

/**
 * The headings of the kit whose parts the handbook does not show yet, each by its words in the
 * list. A heading leaves this list in the change that shows its parts, and the list ends empty.
 */
const OWED: readonly string[] = [
  "type styles",
  "base",
  "button: raised; primary is ink, person is amber, quiet, stop",
  "stop: under a hinged guard",
  "field",
  "panel",
  "readout: figures on a dark plate",
  "table: two densities",
  "tabs, and the dial that echoes them",
  "keeping up with a run's record",
  "a refusal, as the server wrote it",
  "empty, reading, out of reach",
  "a payload",
  "a key",
  "node: a module of the graph",
  "the graph's lines, drawn in SVG",
];

/** Returns each sheet of the handbook, drawn whole, as its theme and its markup, in its order. */
function sheets(): (readonly [string, string])[] {
  const opening = '<div class="hb-sheet" data-theme="';
  return renderToStaticMarkup(<Handbook />)
    .split(opening)
    .slice(1)
    .map((rest) => [rest.slice(0, rest.indexOf('"')), rest] as const);
}

/** Returns the headings of the list whose every class a sheet's markup takes. */
function wholeIn(markup: string): string[] {
  const shown = new Set(
    [...markup.matchAll(/ class="([^"]*)"/gu)].flatMap(([, names]) => names?.split(" ") ?? []),
  );
  return parts.headings
    .filter(({ classes }) => classes.every((name) => shown.has(name)))
    .map(({ heading }) => heading);
}

/** Returns each shape, then each tone, in which no mark of a sheet's markup is drawn. */
function undrawnIn(markup: string): string[] {
  const drawn = SHAPES.flatMap((shape) =>
    TONES.filter((tone) =>
      markup.includes(renderToStaticMarkup(<Mark shape={shape} tone={tone} />)),
    ).map((tone) => [shape, tone] as const),
  );
  return [
    ...SHAPES.filter((shape) => !drawn.some(([one]) => one === shape)),
    ...TONES.filter((tone) => !drawn.some(([, one]) => one === tone)),
  ];
}

/**
 * The handbook shows every part of the kit in both themes, but those of the headings owed, and an
 * owed heading is one that the list names and the handbook does not show whole.
 *
 * Scenario: the handbook is drawn whole, and each of its sheets, read by its theme, is read against
 * the list of the kit's parts and against the kit's shapes and tones.
 *
 * Expected behavior:
 * - it draws one sheet in light, then one in dark;
 * - in each, the headings shown whole are every heading of the list but the owed ones;
 * - in each, a mark is drawn in every shape and in every tone;
 * - each owed heading is a heading of the list.
 */
test("the handbook shows every part of the kit, but the headings owed", () => {
  const headings = parts.headings.map(({ heading }) => heading);
  const due = headings.filter((heading) => !OWED.includes(heading));
  const drawn = sheets();

  expect(drawn.map(([theme, markup]) => [theme, wholeIn(markup)])).toEqual([
    ["light", due],
    ["dark", due],
  ]);
  expect(drawn.map(([, markup]) => undrawnIn(markup))).toEqual([[], []]);
  expect(OWED.filter((heading) => !headings.includes(heading))).toEqual([]);
});
