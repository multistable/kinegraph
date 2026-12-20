// SPDX-License-Identifier: Apache-2.0
// A finding in the form that GitHub reads: its place, its title, what it says and its mend, each
// escaped as the form asks.
import { expect, test } from "vitest";

import { finding } from "../src/findings.ts";

/**
 * A finding is one line, whose values are escaped as the form asks: what it says and its mend by
 * `%`, a carriage return and a line break, and a property by those and `:` and `,` too.
 *
 * Scenario: a finding at a path that holds `,`, `:`, `%` and a line break says a text that holds
 * `%0A` and `%25` as written, `%`, a carriage return and a line break, with a mend that holds `%`
 * and a line break; another is at no line given.
 *
 * Expected behavior:
 * - the first is one line at its line, each value escaped, every `%` once, before the others;
 * - the second is at line 1.
 */
test("a finding is one line, each value escaped as the form asks", () => {
  const escaped = finding(
    "a, b: c/100%\n.dc.html",
    "board-face",
    "holds `%0A` and `%25`, 100%\r\non two lines",
    "mend 1%\nthen",
    4,
  );
  const first = finding("a.css", "stale", "the file is stale", "run it");

  expect([escaped, first]).toEqual([
    "::error file=a%2C b%3A c/100%25%0A.dc.html,line=4,endLine=4,title=board-face::holds `%250A` and `%2525`, 100%25%0D%0Aon two lines%0A  help: mend 1%25%0Athen",
    "::error file=a.css,line=1,endLine=1,title=stale::the file is stale%0A  help: run it",
  ]);
});
