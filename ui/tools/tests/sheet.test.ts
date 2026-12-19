// SPDX-License-Identifier: Apache-2.0
// The canvas's stylesheets: reduced motion, the open fonts, and the kit's parts copied byte for byte.
import { readFileSync } from "node:fs";

import { format } from "prettier";
import { expect, test } from "vitest";

import { kinegraphCss, licenceFile, parts, type Sources, tokensCss } from "../src/sheet.ts";
import { read, type Table } from "../src/table.ts";

const DESIGN = new URL("../../design-system/", import.meta.url);
const taken = read(readFileSync(new URL("foundations/tokens.json", DESIGN), "utf8"));
const TABLE: Table =
  taken.kind === "taken"
    ? taken.table
    : { colours: [], shadows: [], plain: [], fonts: [], faces: [], styles: [] };
const DURATIONS = TABLE.plain.find(({ name }) => name === "duration")?.designTokens ?? [];
const KIT = readFileSync(new URL("components/kit.css", DESIGN), "utf8");
const SIGNED_OFF = readFileSync(
  new URL("canvases/system/ds/kinegraph/kinegraph.css", DESIGN),
  "utf8",
);

/** Returns the sources of the committed design system, with the kit given. */
function sources(kit: string): Sources {
  return {
    table: TABLE,
    kit,
    font: (file) => readFileSync(new URL(file, DESIGN)),
    licence: (family) => readFileSync(new URL(`fonts/${licenceFile(family)}`, DESIGN), "utf8"),
  };
}

/**
 * Under reduced motion every duration is zero: each names `motion-reduced`, which is 0 ms.
 *
 * Scenario: the sheet of the design tokens is written from the committed table.
 *
 * Expected behavior:
 * - `motion-reduced` is `0ms`;
 * - inside the reduced-motion query, every other duration names it, and nothing else is set.
 */
test("under reduced motion, every duration is zero", () => {
  const query = tokensCss(TABLE)
    .split("@media (prefers-reduced-motion: reduce) {")
    .slice(1)
    .join("");

  expect(DURATIONS.find(({ name }) => name === "motion-reduced")).toHaveProperty("value", "0ms");
  expect(query.match(/--[\w-]+: [^;]+;/gu)).toEqual(
    DURATIONS.filter(({ name }) => name !== "motion-reduced").map(
      ({ name }) => `--${name}: var(--motion-reduced);`,
    ),
  );
});

/**
 * Each face has its file and its open licence, and the sheet that a board links carries both.
 *
 * Scenario: the sheet is written from the committed sources, and each font of the table is
 * looked for in it.
 *
 * Expected behavior:
 * - each face's licence is the SIL Open Font License;
 * - each font's file is in the sheet, whole, as a `data:` address;
 * - after the licences, the sheet names no outside address.
 */
test("each face has its file and its open licence, and the sheet carries both", () => {
  const sheet = kinegraphCss(sources(KIT));
  const { font, licence } = sources(KIT);

  for (const { family, file } of TABLE.fonts) {
    expect(licence(family)).toContain("SIL Open Font License, Version 1.1");
    expect(sheet).toContain(`base64,${Buffer.from(font(file)).toString("base64")}'`);
  }
  expect(TABLE.fonts).toHaveLength(4);
  expect(sheet.slice(sheet.indexOf("@font-face"))).not.toMatch(/https?:/u);
});

/**
 * The kit's parts are copied into the sheet byte for byte, after the head comment of their file.
 *
 * Scenario: the sheet is written from the committed kit, and from the kit laid out by Prettier.
 *
 * Expected behavior:
 * - the committed kit writes the signed-off sheet, byte for byte;
 * - the head comment of `kit.css` is not in it;
 * - the kit laid out otherwise writes another sheet.
 */
test("the kit is copied byte for byte, so a kit laid out otherwise writes another sheet", async () => {
  const laidOut = await format(KIT, { parser: "css", printWidth: 100 });

  expect(kinegraphCss(sources(KIT)) === SIGNED_OFF).toBe(true);
  expect(parts(KIT)).toMatch(/^\[data-theme\] \{/u);
  expect(SIGNED_OFF).not.toContain("Prettier leaves it");
  expect(laidOut).not.toBe(KIT);
  expect(kinegraphCss(sources(laidOut)) === SIGNED_OFF).toBe(false);
});
