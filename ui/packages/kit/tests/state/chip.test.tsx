// SPDX-License-Identifier: Apache-2.0
// A chip as HTML: a state alone, and a state with what its run waits for, as the boards of the
// system canvas write them.
import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";

import { Chip, type Look } from "../../src/state/index.ts";

/** A run that is running, and what it waits for: a person's approval. */
const RUNNING: Look = { shape: "half-lit", tone: "running", word: "running" };
const APPROVAL: Look = { shape: "diamond", tone: "person", word: "approval" };

/** Returns a chip as HTML, each line and fill of its marks closed as a board closes them. */
function html(chip: ReactElement): string {
  return renderToStaticMarkup(chip).replaceAll(/><\/(?:rect|path)>/gu, "/>");
}

/**
 * A chip draws a state as the boards do: its small mark in its tone, then its word.
 *
 * Scenario: a chip of a running run that waits for nothing is drawn.
 *
 * Expected behavior:
 * - it is the chip that the board `S10-Components` writes for `running`, and nothing more.
 */
test("a chip draws a state as the boards do", () => {
  expect(html(<Chip state={RUNNING} />)).toBe(
    '<span class="k-chip"><span class="k-inline k-tone-running"><svg class="k-mark k-tone-running k-mark--small" viewBox="0 0 16 16" aria-hidden="true"><rect class="s" x="2" y="2" width="12" height="12"/><rect class="n" x="2" y="2" width="6" height="12"/></svg>running</span></span>',
  );
});

/**
 * A chip draws what its run waits for after the state, apart: a `·`, its own mark, and its word in its own tone.
 *
 * Scenario: a chip of a running run that waits for an approval is drawn.
 *
 * Expected behavior:
 * - it is the chip that the board `S08-States` writes for `running · approval`.
 */
test("a chip draws the open kind after the state, in its own tone", () => {
  expect(html(<Chip state={RUNNING} open={APPROVAL} />)).toBe(
    '<span class="k-chip"><span class="k-inline k-tone-running"><svg class="k-mark k-tone-running k-mark--small" viewBox="0 0 16 16" aria-hidden="true"><rect class="s" x="2" y="2" width="12" height="12"/><rect class="n" x="2" y="2" width="6" height="12"/></svg>running</span><span class="k-chip-sep">·</span><svg class="k-mark k-tone-person k-mark--small" viewBox="0 0 16 16" aria-hidden="true"><path class="d" d="M8 1.2 L14.8 8 L8 14.8 L1.2 8 Z"/></svg><span class="k-tone-person">approval</span></span>',
  );
});
