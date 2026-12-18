// SPDX-License-Identifier: Apache-2.0
// A case of the perch rule `a-test-says-what-it-checks`: holds.
// Why: the test has no text above it, and a test with no such text satisfies the rule.
// No package holds this file: perch reads it, and nothing runs it.
import { expect, test } from "vitest";

function joined(parts: string[]): string {
  return parts.join("/");
}

test("parts are joined by a slash", () => {
  expect(joined(["a", "b"])).toBe("a/b");
});
