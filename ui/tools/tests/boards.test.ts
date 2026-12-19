// SPDX-License-Identifier: Apache-2.0
// The board lint: the signed-off boards pass it, and each fault planted in a small board is refused
// at its line, by its design rule.
import { expect, test } from "vitest";

import { ADDITION, boardFaults, type Fault } from "../src/boards.ts";
import { boards, drawnWith } from "../src/files.ts";

const ROOT = new URL("../../../", import.meta.url);

/** The system as the repository holds it: the canvas's stylesheet, and the type scale. */
const SYSTEM = drawnWith(ROOT) ?? {
  declared: new Set<string>(),
  classes: new Set<string>(),
  sizes: new Set<string>(),
};

/** Returns a board as a canvas writes one: its links, its own styles on line 7, then its body. */
function board(
  styles: string,
  body: string,
  links = '<link rel="stylesheet" href="ds/kinegraph/kinegraph.css">',
): string {
  return [
    "<!doctype html>",
    '<html lang="en">',
    "<head>",
    '<script src="./support.js"></script>',
    links,
    "<style>",
    styles,
    "</style>",
    "</head>",
    `<body>${body}</body>`,
    "</html>",
  ].join("\n");
}

/** Returns each fault as its design rule's word and its line. */
function where(faults: readonly Fault[]): string[] {
  return faults.map(({ rule, line }) => `${rule}:${line}`);
}

/**
 * Every board of every canvas is drawn on the system.
 *
 * Scenario: the board lint reads each committed board against the canvas's stylesheet and the type scale.
 *
 * Expected behavior:
 * - the canvas `system` has its 18 boards;
 * - no board has a fault.
 */
test("every committed board is drawn on the system", () => {
  const found = boards(ROOT);

  const faults = found.flatMap(({ path, text }) =>
    boardFaults(text, SYSTEM).map(({ rule, line, says }) => `${path}:${line}: [${rule}] ${says}`),
  );

  expect(found.filter(({ path }) => path.includes("/canvases/system/"))).toHaveLength(18);
  expect(faults).toEqual([]);
});

/**
 * A board that does not link the canvas's stylesheet, or that links or reaches anything else, is refused.
 *
 * Scenario: a board links a sheet on the web, imports another, and reads an image by its address.
 *
 * Expected behavior:
 * - the missing sheet is said on line 1;
 * - the link, its address, the import and the `url()` are each said at their line;
 * - a `url(#…)` of a part of the board itself is not.
 */
test("a board that links anything but the canvas's stylesheet is refused", () => {
  const source = board(
    '@import "other.css";\n.sheet{filter:url(#deutan)}\n.cell{background-image:url(cell.png)}',
    "<p>sample titles</p>",
    '<link rel="stylesheet" href="https://example.org/fonts.css">',
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual([
    "board-links:1",
    "board-links:5",
    "board-links:5",
    "board-links:7",
    "board-links:9",
  ]);
});

/**
 * A colour, a face or a size of a board's own is refused, where a design token's is not.
 *
 * Scenario: a board's styles write a hex colour, a named colour, a colour function, a face by its
 * name and two sizes off the type scale; its other styles read design tokens, and a colour's value
 * stands as text.
 *
 * Expected behavior:
 * - each is refused at its line, by `board-colour`, `board-face` or `board-size`;
 * - the text `#ffb23d`, the design tokens and a size of the scale are not.
 */
test("a colour, a face or a size of a board's own is refused", () => {
  const source = board(
    [
      ".note{color:#ffb23d}",
      ".prose{color:red;font:400 12px/1.45 var(--font-text)}",
      ".cell{background:rgb(0 0 0)}",
      '.refs{font-family:"Inter", sans-serif}',
      ".row{font-size:15px}",
    ].join("\n"),
    '<span style="font:700 9px/1 var(--font-mono);color:var(--ink)">#ffb23d</span>',
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual([
    "board-colour:7",
    "board-colour:8",
    "board-colour:9",
    "board-face:10",
    "board-size:11",
    "board-size:14",
  ]);
});

/**
 * A design token that the stylesheet does not declare is refused, unless the board declares it.
 *
 * Scenario: a board reads `--ink`, which the stylesheet declares, `--glow`, which nothing declares, and
 * `--gap`, which the board declares.
 *
 * Expected behavior:
 * - `--glow` alone is refused, at its line.
 */
test("a design token that the stylesheet does not declare is refused", () => {
  const source = board(
    ".sheet{--gap:8px;gap:var(--gap)}\n.note{color:var(--ink)}\n.prose{color:var(--glow)}",
    "",
  );

  expect(boardFaults(source, SYSTEM).map(({ rule, line, says }) => [rule, line, says])).toEqual([
    ["board-token", 9, "--glow is no design token of the stylesheet"],
  ]);
});

/**
 * A class of a board's own, past its frame, is an addition that a post-it must name.
 *
 * Scenario: a board defines the frame's `.note`, and two classes of its own, `.chip-filter` and
 * `.bar-shell`; a post-it headed as an addition names the first alone.
 *
 * Expected behavior:
 * - `.bar-shell` alone is refused, at the line that defines it.
 */
test("an addition that no post-it names is refused", () => {
  const source = board(
    ".note{color:var(--ink-muted)}\n.chip-filter{gap:var(--space-4)}\n.bar-shell{gap:var(--space-8)}",
    `<div class="postit"><b>${ADDITION}</b>chip-filter: a chip that opens a choice</div>`,
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual(["board-addition:9"]);
});

/**
 * A class `k-` that the kit does not define is refused, once, where the board first names it.
 *
 * Scenario: a board names the kit's `k-chip` and the signed-off `k-node--pending`, and twice
 * `k-chip--glow`, which the kit does not define.
 *
 * Expected behavior:
 * - `k-chip--glow` alone is refused, at the line that first names it.
 */
test("a part that the kit does not define is refused", () => {
  const source = board(
    "",
    '<span class="k-chip">ok</span>\n<span class="k-chip k-chip--glow">new</span>\n<span class="k-node--pending k-chip--glow"></span>',
  );

  expect(boardFaults(source, SYSTEM).map(({ rule, line, says }) => [rule, line, says])).toEqual([
    ["board-part", 11, "the class `k-chip--glow` is no part of the kit"],
  ]);
});
