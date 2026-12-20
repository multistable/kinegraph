// SPDX-License-Identifier: Apache-2.0
// The design system as the repository holds it: its generated files current, and the canvas's
// stylesheet the one signed off.
import { expect, test } from "vitest";

import { DESIGN, generate, GENERATED, textOf } from "../src/files.ts";

const ROOT = new URL("../../../", import.meta.url);
const outcome = generate(ROOT);
const written = outcome.kind === "written" ? outcome.files : [];

/**
 * The committed generated files are what their sources write now.
 *
 * Scenario: every generated file is written again from the committed sources.
 *
 * Expected behavior:
 * - the sources are taken, and the canvas's design tokens and stylesheet are written;
 * - each is the committed file, byte for byte.
 */
test("the committed generated files are what their sources write", () => {
  const stale = written.filter(({ path, text }) => textOf(ROOT, path) !== text);

  expect(outcome.kind).toBe("written");
  expect(written.map(({ path }) => path)).toEqual(Object.values(GENERATED));
  expect(stale.map(({ path }) => path)).toEqual([]);
});

/**
 * The canvas's stylesheet, written from the code, is the one that the system canvas was signed off with.
 *
 * Scenario: the generated `kinegraph.css` is compared with the system canvas's own copy.
 *
 * Expected behavior:
 * - they are equal, byte for byte.
 */
test("the generated sheet is the signed-off one, byte for byte", () => {
  const sheet = written.find(({ path }) => path === GENERATED.sheet)?.text;
  const signedOff = textOf(ROOT, `${DESIGN}/canvases/system/ds/kinegraph/kinegraph.css`);

  expect(sheet === signedOff).toBe(true);
});
