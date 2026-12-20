// SPDX-License-Identifier: Apache-2.0
// The type of the answer of `describe`. `tsc` judges it: a line below that should be an error and is none fails there.
import { expect, test } from "vitest";

import type { Context, Description } from "../src/describe.ts";

/**
 * The type holds the answer that the program gives, and no other.
 *
 * Scenario: the program's answer is written as the type; then one fault at a time is planted: a context that the schema lacks, no version, and no licence.
 *
 * Expected behavior:
 * - the answer is of the type;
 * - each planted one is an error to the compiler.
 */
test("the type holds the program's answer and no other", () => {
  const contexts: Context[] = ["intake", "rehearsals", "runs", "releases", "graphs", "access"];
  const answer: Description = {
    name: "kinegraph",
    version: "0.1.0-alpha.0",
    licence: "Apache-2.0",
    contexts,
  };

  // @ts-expect-error: the schema has no context `billing`.
  const another: Description = { ...answer, contexts: ["billing"] };
  // @ts-expect-error: the schema requires `version`.
  const lacking: Description = { name: "kinegraph", licence: "Apache-2.0", contexts };
  // @ts-expect-error: the schema requires `licence`.
  const unlicensed: Description = { name: "kinegraph", version: "0.1.0-alpha.0", contexts };

  expect([another.contexts, "version" in lacking, "licence" in unlicensed]).toEqual([
    ["billing"],
    false,
    false,
  ]);
});
