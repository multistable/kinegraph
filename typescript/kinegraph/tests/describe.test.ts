// SPDX-License-Identifier: Apache-2.0
// The type of the description of the program. `tsc` judges it: a line below that should be an error and is none fails there.
import { expect, test } from "vitest";

import type { Context, Program } from "../src/describe.ts";

/**
 * The type holds the answer that the program gives, and one of a later build, and no other. The contexts are a set that no page calls closed, so a later build may add one, which a reader takes as a name (versions §2).
 *
 * Scenario: the program's answer is written as the type, and so is one with a context `billing` that this build does not write; then one fault at a time is planted: no version, and no licence.
 *
 * Expected behavior:
 * - the answer, and the one of a later context, are of the type;
 * - each planted one is an error to the compiler.
 */
test("the type holds the program's answer and a later one, and no other", () => {
  const contexts: Context[] = ["intake", "rehearsals", "runs", "releases", "graphs", "access"];
  const answer: Program = {
    name: "kinegraph",
    version: "0.1.0-alpha.0",
    licence: "Apache-2.0",
    contexts,
  };

  const another: Program = { ...answer, contexts: ["billing"] };
  // @ts-expect-error: the schema requires `version`.
  const lacking: Program = { name: "kinegraph", licence: "Apache-2.0", contexts };
  // @ts-expect-error: the schema requires `licence`.
  const unlicensed: Program = { name: "kinegraph", version: "0.1.0-alpha.0", contexts };

  expect([another.contexts, "version" in lacking, "licence" in unlicensed]).toEqual([
    ["billing"],
    false,
    false,
  ]);
});
