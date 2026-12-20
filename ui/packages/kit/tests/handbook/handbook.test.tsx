// SPDX-License-Identifier: Apache-2.0
// The handbook as HTML, read against the list of the kit's parts that the design system gives: it
// shows every part in both themes, but the headings that a later change owes.
import parts from "kinegraph-design-system/parts.json" with { type: "json" };
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";

import { Sheet, type Theme } from "../../src/handbook/handbook.tsx";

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

/** Returns every class that an element of the handbook takes, in a theme. */
function shownIn(theme: Theme): Set<string> {
  const html = renderToStaticMarkup(<Sheet theme={theme} />);
  return new Set(
    [...html.matchAll(/ class="([^"]*)"/gu)].flatMap(([, names]) => names?.split(" ") ?? []),
  );
}

/** Returns the headings of the list whose every class a theme's handbook shows. */
function wholeIn(theme: Theme): string[] {
  const shown = shownIn(theme);
  return parts.headings
    .filter(({ classes }) => classes.every((name) => shown.has(name)))
    .map(({ heading }) => heading);
}

/**
 * The handbook shows every part of the kit in both themes, but those of the headings owed, and an
 * owed heading is one that the list names and the handbook does not show whole.
 *
 * Scenario: the handbook is drawn in light and in dark, and the classes that it takes are read
 * against the list of the kit's parts.
 *
 * Expected behavior:
 * - in each theme, the headings shown whole are every heading of the list but the owed ones;
 * - each owed heading is a heading of the list.
 */
test("the handbook shows every part of the kit, but the headings owed", () => {
  const headings = parts.headings.map(({ heading }) => heading);
  const due = headings.filter((heading) => !OWED.includes(heading));

  expect([wholeIn("light"), wholeIn("dark")]).toEqual([due, due]);
  expect(OWED.filter((heading) => !headings.includes(heading))).toEqual([]);
});
