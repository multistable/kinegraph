// SPDX-License-Identifier: Apache-2.0
// A label as HTML, as the boards of the system canvas write it.
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";

import { Label } from "../../src/state/index.ts";

/**
 * A label draws its name, then its text, each as written.
 *
 * Scenario: the label `channel` of text `web` is drawn, then one whose text holds a `<`.
 *
 * Expected behavior:
 * - the first is the label that the board `S10-Components` writes;
 * - the second shows its text as written, escaped, and adds nothing.
 */
test("a label draws its name, then its text", () => {
  expect(renderToStaticMarkup(<Label name="channel" text="web" />)).toBe(
    '<span class="k-label"><span class="k-label-name">channel</span><span class="k-label-text">web</span></span>',
  );
  expect(renderToStaticMarkup(<Label name="note" text="a<b" />)).toBe(
    '<span class="k-label"><span class="k-label-name">note</span><span class="k-label-text">a&lt;b</span></span>',
  );
});
