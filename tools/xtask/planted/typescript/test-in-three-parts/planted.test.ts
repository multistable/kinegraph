// SPDX-License-Identifier: Apache-2.0
// A planted fault.
import { expect, test } from "vitest";

/**
 * One is one.
 *
 * Expected behavior:
 * - it is.
 */
// The fault: it does not say what is done.
test("one is one", () => {
  expect(Number("1")).toBe(1);
});
