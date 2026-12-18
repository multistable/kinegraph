// SPDX-License-Identifier: Apache-2.0
// A case of the perch rule `a-test-says-what-it-checks`: breach.
// Why: the list promises that the first refusal is reported, and the body never looks at
// what was reported; it asserts only the value the client ends with.
// No package holds this file: perch reads it, and nothing runs it.
import { expect, test } from "vitest";

async function fetchWithRetry(
  call: () => Promise<number>,
  report: (error: unknown) => void,
): Promise<number> {
  try {
    return await call();
  } catch (error) {
    report(error);
    return await call();
  }
}

// The client reports a refusal, and asks again.
//
// Scenario: a call that is refused the first time and answers 7 the second.
//
// Expected behavior:
// - the first refusal is reported;
// - the client answers 7.
test("a refused call is reported and asked again", async () => {
  let calls = 0;
  const call = async () => {
    calls += 1;
    if (calls === 1) throw new Error("refused");
    return 7;
  };
  expect(await fetchWithRetry(call, () => {})).toBe(7);
});
