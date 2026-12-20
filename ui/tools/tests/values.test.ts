// SPDX-License-Identifier: Apache-2.0
// The values that a board's CSS gives, as the check `boards` reads them: a colour, a face or a size
// of a board's own is refused, and so is a design token that the stylesheet does not declare, or
// that the board declares again, each at its line.
import { expect, test } from "vitest";

import { board, faultsOf, times, where } from "./helpers/board.ts";

/**
 * A colour, a face or a size of a board's own is refused, where a design token's is not, wherever
 * CSS reads one.
 *
 * Scenario: a board's styles write colours in hex, by name and by each function of colour, in
 * properties of colour and of other kinds, in a board's own custom property, nested in another
 * function, by each function of colour over a design token, one in capitals, and in an element's
 * own `style`, quoted either way; faces by name, in a list, after a design token's, before one in a
 * `font` and after one there, through a board's own custom property and as a design token's
 * fallback; sizes off the type scale, through a board's own custom property, in `rem`, by `calc()`
 * and `min()`, as a design token's fallback, and as SVG's attributes, each of colour, face and
 * size; a face as a CSS-wide keyword among others, and as a design token of a colour; a size by a
 * property in capitals. A `<style>` with an attribute of its own holds a colour. Its other styles
 * read design tokens, a size and a face by `var()` in either case, give each CSS-wide keyword as a
 * face or a size, name parts of the board by `url(#…)`, write `transparent` in either case,
 * `currentcolor` in either case, `unset` and a colour's name as a string, take a size of the scale
 * before a line height with or without spaces and before `!important`, and hide a colour in a
 * comment, and a face's design token after one in SVG's attribute. An HTML element has SVG's
 * attributes of colour. One block, and one element's `style`, start a line of their own.
 *
 * Expected behavior:
 * - each is refused at its line, by `board-colour`, `board-face` or `board-size`, each colour once;
 * - the text `#ffb23d`, the design tokens, the CSS-wide keywords alone, the names of parts,
 *   `transparent`, `currentcolor`, `unset`, the string, the sizes of the scale, the comments and
 *   the HTML element's attributes are not.
 */
test("a colour, a face or a size of a board's own is refused", () => {
  const source = board(
    [
      ".note{color:#ffb23d}",
      ".prose{color:red;font:400 12px/1.45 var(--font-text)}",
      ".cell{background:rgb(0 0 0)}",
      '.refs{font-family:"Inter", sans-serif;font-family:inherit, serif;font-family:var(--ink);font:400 12px Inter, var(--font-text);font:400 9px var(--font-text), serif}',
      ".row{font-size:15px;FONT-SIZE:9px}",
      ".cell{background:#fff;border:1px solid #0a0a0a;outline:1px solid #ffb23dff}",
      ".refs{background:hsl(0 0% 0%);border:1px solid hsla(0 0% 0% / 1);outline:1px solid hwb(0 0% 0%)}",
      ".refs{box-shadow:0 0 lab(0 0 0);text-decoration:underline lch(0 0 0);column-rule:1px solid oklab(0 0 0)}",
      ".refs{text-shadow:0 0 oklch(0 0 0);border-image:linear-gradient(color(srgb 0 0 0), red) 1;border-top:1px solid rgba(0 0 0 / 1)}",
      ".note{fill:red;stroke:red;background-color:red;border-color:red;border-top-color:red;outline-color:red;caret-color:red;accent-color:red}",
      ".sheet{filter:url(#ad) url(#beefy);font-family:inherit;font-family:initial;font-size:unset;font:revert;font-size:revert-layer}",
      ".refs{font-family:var(--font-text), serif;font:400 12px var(--font-text)}",
      ".row{font-size:0;font:0 var(--font-text)}",
      ".note{/* color: red; */ gap: var(--space-4)}",
      "/**/.cell{fill:red}/* the end */",
      ".cell{\nfill:0\n}",
      ".prose{--c: red; color: var(--c)}",
      ".prose{--font-x: Inter; font-family: var(--font-x)}",
      ".prose{--s: 9px; font-size: var(--s)}",
      ".prose{--gap2: #f00}",
      ".prose{font-size:0.5rem;font-size:calc(9px);font-size:min(10px, 2vw)}",
      ".prose{color:light-dark(red, blue);background:color-mix(in srgb, red, var(--ink));color:rgb(from var(--ink) r g b / 50%);border-color:color-mix(in srgb, var(--ink) 40%, transparent);outline-color:contrast-color(var(--ink));color:rgba(var(--ink));color:hsl(var(--ink));color:hsla(var(--ink));color:hwb(var(--ink));color:lab(var(--ink));color:lch(var(--ink));color:oklab(var(--ink));color:oklch(var(--ink));color:color(var(--ink));color:RGB(var(--ink))}",
      ".prose{font:400 12px var(--font-text), serif;font-family:var(--font-text, Inter);font-size:var(--ink, 9px)}",
      '.prose{color:unset;color:currentcolor;outline-color:currentColor;background:transparent;content:"red";border-color:TRANSPARENT}',
      ".prose{font:400 12px var(--font-text) !important;font:400 12px / 10px var(--font-text);font:400 12px/1.45 var(--font-text);font-size:var(--mark-small);font:400 var(--mark-small) var(--font-text);font-family:VAR(--font-text)}",
    ].join("\n"),
    [
      '<span style="font:700 9px/1 var(--font-mono);color:var(--ink)">#ffb23d</span>',
      '<span\nstyle="color:red">x</span>',
      '<div style="background:white"></div><div style="border:1px solid black"></div><div style="box-shadow:0 0 2px black"></div><div fill="red" color="red"></div>',
      '<svg><circle fill="#ff0000"/><text font-size="9">x</text><stop stop-color="red"/><rect fill="url(#hatch)"/></svg>',
      '<svg><circle stroke="red" flood-color="red" lighting-color="red" color="red"/><text font-family="Inter">y</text><text font-family="/* the face */ var(--font-text)">z</text></svg>',
      "<i style='color:red;font-size:9px'>i</i>",
      '<style type="text/css">.note{color:red}</style>',
    ].join("\n"),
  );

  expect(where(source)).toEqual([
    ...[7, 8, 9].map((line) => `board-colour:${line}`),
    ...times("board-face", 10, 5),
    "board-size:10",
    ...times("board-size", 11, 2),
    ...times("board-colour", 12, 3),
    ...times("board-colour", 13, 3),
    ...times("board-colour", 14, 3),
    ...times("board-colour", 15, 4),
    ...times("board-colour", 16, 8),
    "board-face:18",
    ...times("board-size", 19, 2),
    "board-colour:21",
    "board-colour:25",
    "board-face:26",
    "board-size:27",
    "board-colour:28",
    ...times("board-size", 29, 3),
    ...times("board-colour", 30, 16),
    "board-face:31",
    "board-face:31",
    "board-size:31",
    "board-size:36",
    "board-colour:38",
    ...times("board-colour", 39, 3),
    "board-colour:40",
    "board-size:40",
    "board-colour:40",
    ...times("board-colour", 41, 4),
    "board-face:41",
    "board-colour:42",
    "board-size:42",
    "board-colour:43",
  ]);
});

/**
 * A face or a size read from a design token that the board declares again, or that nothing
 * declares, is the board's own.
 *
 * Scenario: four boards each give a design token of the stylesheet a value of their own and read
 * it: a face's and a size's, each in a `<style>` and in an element's `style`. Two more read a face
 * and a size from a custom property that neither the stylesheet nor the board declares.
 *
 * Expected behavior:
 * - each is refused at its line, by `board-face` or `board-size`, and says the value read, the
 *   property or the size first, in backticks;
 * - the two that nothing declares are refused by `board-token` too.
 */
test("a face or a size from a design token that the board declares again, or none declares, is refused", () => {
  const again = [
    board('.note{--font-text:"Comic Sans MS",cursive;font-family:var(--font-text)}', ""),
    board(".note{--mark-small:9px;font-size:var(--mark-small)}", ""),
    board("", '<i style="--font-text:serif;font:400 12px var(--font-text)">i</i>'),
    board("", '<i style="--mark-small:9px;font-size:var(--mark-small)">i</i>'),
    board(".note{font-family:var(--font-nope)}", ""),
    board(".note{font-size:var(--nope)}", ""),
  ];

  expect(again.map((one) => faultsOf(one))).toEqual([
    [["board-face", 7, "`font-family` names a face of the board's own, var(--font-text)"]],
    [["board-size", 7, "`var(--mark-small)` is not on the type scale"]],
    [["board-face", 10, "`font` names a face of the board's own, 400 12px var(--font-text)"]],
    [["board-size", 10, "`var(--mark-small)` is not on the type scale"]],
    [
      ["board-token", 7, "`--font-nope` is no design token of the stylesheet"],
      ["board-face", 7, "`font-family` names a face of the board's own, var(--font-nope)"],
    ],
    [
      ["board-token", 7, "`--nope` is no design token of the stylesheet"],
      ["board-size", 7, "`var(--nope)` is not on the type scale"],
    ],
  ]);
});

/**
 * A design token that the stylesheet does not declare is refused, unless the board declares it.
 *
 * Scenario: a board reads `--ink`, which the stylesheet declares, `--glow` and `--y`, which nothing
 * declares, `--map`, which the stylesheet's selector `.k-node--map:` holds as no design token,
 * `---x`, a fallback's `--glow2`, `--Space-4` in another case than the stylesheet's, `color`, a
 * property that both declare but no custom one, and in an SVG attribute `--nope`; and `--gap`,
 * `--x`, `--col-2` and `--gap_s`, which the board declares.
 *
 * Expected behavior:
 * - each that nothing declares is refused, read whole, each at its line;
 * - what the board declares is not.
 */
test("a design token that the stylesheet does not declare is refused", () => {
  const source = board(
    [
      ".sheet{--gap:8px;gap:var(--gap)}",
      ".note{color:var(--ink)}",
      ".prose{color:var(--glow)}",
      ".cell{--x:8px;gap:var(--x);margin:var(--y);padding:var(--map)}",
      ".cell{--col-2:8px;--gap_s:4px;gap:var(--col-2) var(--gap_s)}",
      ".cell{margin:var(---x);color:var(--ink, var(--glow2))}",
      ".cell{gap:var(--Space-4);margin:var(color)}",
    ].join("\n"),
    '<svg><rect fill="var(--nope)"/></svg>',
  );

  expect(faultsOf(source)).toEqual(
    [
      [9, "--glow"],
      [10, "--y"],
      [10, "--map"],
      [12, "---x"],
      [12, "--glow2"],
      [13, "--Space-4"],
      [13, "color"],
      [16, "--nope"],
    ].map(([line, name]) => [
      "board-token",
      line,
      `\`${name}\` is no design token of the stylesheet`,
    ]),
  );
});
