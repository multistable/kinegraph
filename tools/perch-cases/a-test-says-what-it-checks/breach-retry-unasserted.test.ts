// SPDX-License-Identifier: Apache-2.0
// A case of the perch rule `a-test-says-what-it-checks`: breach.
// Why: the list promises that the client retries once, and the body asserts only the
// value it ends with; no assertion counts the calls.
// No package holds this file: perch reads it, and nothing runs it.
import { expect, test } from "vitest";

async function fetchWithRetry(call: () => Promise<number>): Promise<number> {
  try {
    return await call();
  } catch {
    return await call();
  }
}

// The client asks again once when the first call fails.
//
// Scenario: a call that fails the first time and answers 7 the second.
//
// Expected behavior:
// - the client retries once;
// - it answers 7.
test("the client retries once", async () => {
  let calls = 0;
  const call = async () => {
    calls += 1;
    if (calls === 1) throw new Error("refused");
    return 7;
  };
  expect(await fetchWithRetry(call)).toBe(7);
});
