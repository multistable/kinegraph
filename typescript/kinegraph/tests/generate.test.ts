// SPDX-License-Identifier: Apache-2.0
// The generated types against the schemas that they are written from.
import { readFile } from "node:fs/promises";

import { expect, test } from "vitest";

import { stale, written } from "../generate.mjs";

const SCHEMA = "contracts/schemas/describe.v1.json";
const committed = await readFile(new URL("../src/describe.ts", import.meta.url), "utf8");

/**
 * The committed types are what their schema says now.
 *
 * Scenario: the types of `describe` are written again from the committed schema.
 *
 * Expected behavior:
 * - the committed file is not stale.
 */
test("the committed types are what their schema says", async () => {
  expect(stale(committed, await written(SCHEMA))).toBe(false);
});

/**
 * Types that were edited by hand, or left behind by a change of their schema, are stale.
 *
 * Scenario: the committed types are planted with one fault at a time: a field's name changed, the last line feed lost, and no file at all.
 *
 * Expected behavior:
 * - each is stale.
 */
test("planted types are stale", async () => {
  const text = await written(SCHEMA);
  const renamed = committed.replace("version:", "release:");
  expect(renamed).not.toBe(committed);

  const planted = [renamed, committed.trimEnd(), undefined];

  expect(planted.map((types) => stale(types, text))).toEqual([true, true, true]);
});
