// SPDX-License-Identifier: Apache-2.0
// The check `boards`: the signed-off boards pass it, each fault of a board's links, lines, classes
// and parts planted in a small board is refused at its line, by its design rule, CSS that a parser
// cannot read is refused at its line, and the program says each fault and how it exits. The values
// that a board's CSS gives are `values.test.ts`'s.
import { readFileSync } from "node:fs";

import { expect, test } from "vitest";

import { ADDITION, boardFaults, MENDS } from "../src/boards.ts";
import { boards, GENERATED } from "../src/files.ts";
import { board, faultsOf, SMALL, SYSTEM, where } from "./helpers/board.ts";
import { holding, ROOT, run, TABLE, taking } from "./helpers/repository.ts";

/**
 * Every board of every canvas is drawn on the system.
 *
 * Scenario: the check `boards` reads each committed board against the canvas's stylesheet and the
 * type scale.
 *
 * Expected behavior:
 * - the canvas `system` has its 18 boards;
 * - no board has a fault.
 */
test("every committed board is drawn on the system", () => {
  const found = boards(ROOT);

  const faults = found.flatMap(({ path, text }) =>
    boardFaults(path, text, SYSTEM).map(
      ({ title, line, says }) => `${path}:${line}: [${title}] ${says}`,
    ),
  );

  expect(found.filter(({ path }) => path.includes("/canvases/system/"))).toHaveLength(18);
  expect(faults).toEqual([]);
});

/**
 * A board that does not link the canvas's stylesheet, or that links or reaches anything else, is
 * refused, as a browser reads its HTML and its CSS.
 *
 * Scenario: a board links a sheet on the web, a script by `http:`, a script of no address, a sheet
 * and a script by other quotes or none, and no canvas's stylesheet; its CSS imports a sheet, in
 * either case, reads an image, a quoted image, one inside `image-set()`, a font, a namespace and an
 * image inside `@supports` by `url()`, and parts of itself by `url(#…)`; its body leads by SVG's
 * `xlink:href`, by an image's address on the web or of its own, by `srcset` naming the canvas's
 * script, `poster`, `data`, `action`, `formaction` and `ping`, inside a template, and by an
 * element's own `style`, and it holds the canvas's script with no `./`, an address in its text, a
 * link to the sheet that loads nothing, and SVG's own namespace. Five boards link the sheet by
 * `rel` among other words, after each ASCII space, in another case, and by `./`; a last one leads
 * to the sheet by an `<a>` whose `rel` is `stylesheet`, and by a `<link>` whose `rel` is not.
 *
 * Expected behavior:
 * - the missing sheet is said on line 1, and each link and address at its line;
 * - a part of the board itself, the canvas's script, the text, the namespace and `<a>`'s address
 *   are not;
 * - the five boards have no fault, and the last does not link the sheet.
 */
test("a board that links anything but the canvas's stylesheet is refused", () => {
  const source = board(
    [
      '@import "other.css"; @IMPORT "more.css";',
      ".sheet{filter:url(#deutan)}",
      ".cell{background-image:url(cell.png);mask:image-set(url(m.png) 1x)}",
      `.note{filter:url("#protan") url('#tritan');background:url("x.png")}`,
      "@font-face{src:url(f.woff2)} @supports (background:url(s.png)){}",
      "@namespace svg url(https://example.org/ns);",
    ].join("\n"),
    [
      '<svg xmlns="http://www.w3.org/2000/svg"><use xlink:href="sprite.svg#a"/><use href="#a"/></svg>',
      '<img src="//example.org/a.png"><img src="https://www.w3.org/Icons/w3c_home.png"><img src="cell.png">',
      '<img srcset="support.js"><video poster="p.png"></video><object data="d.svg"></object>',
      '<form action="/go"><button formaction="/go">go</button></form><a ping="https://example.org/p" href="#top">top</a>',
      '<template><img src="t.png"></template><i style="background:url(i.png)">i</i>',
      '<script src="support.js"></script><span>https://hooks.example.org/run</span><a href="ds/kinegraph/kinegraph.css">sheet</a>',
      '<svg><rect fill="url(#hatch)"/></svg><script>let x</script>',
    ].join("\n"),
    [
      '<link rel="stylesheet" href="https://example.org/fonts.css">',
      '<script src="http://example.org/x.js"></script><script src=""></script>',
      "<link rel='stylesheet' href='other.css'><script src=other.js></script>",
    ].join(""),
  );
  const linked = ["&#9;", "&#10;", "&#12;", "&#13;", " "].map((space) =>
    board("", "", `<link rel="preload${space}Stylesheet" href="./ds/kinegraph/kinegraph.css">`),
  );
  const unlinked = board(
    "",
    '<a rel="stylesheet" href="ds/kinegraph/kinegraph.css">sheet</a>',
    '<link rel="preload" href="ds/kinegraph/kinegraph.css">',
  );

  expect(where(source)).toEqual(
    [
      1, 5, 5, 5, 5, 5, 7, 7, 9, 9, 10, 11, 11, 12, 15, 16, 16, 16, 17, 17, 17, 18, 18, 18, 19, 19,
    ].map((line) => `board-links:${line}`),
  );
  expect([...linked.map((one) => faultsOf(one)), where(unlinked)]).toEqual([
    ...linked.map(() => []),
    ["board-links:1"],
  ]);
});

/**
 * CSS is refused at the line where it stands, past the line of the tag that holds it.
 *
 * Scenario: a board's `<style>` writes its tag over two lines, an element's `style` runs onto a
 * second line, and an SVG element has a `style` of its own; each holds a colour.
 *
 * Expected behavior:
 * - each colour is refused at its own line: the `<style>`'s and the `style`'s on their second.
 */
test("CSS is refused at its own line, past the line of its tag", () => {
  const source = board(
    "",
    [
      '<style\nmedia="all">.note{color:red}</style>',
      '<i style="gap:0;\ncolor:red">i</i>',
      '<svg><rect style="fill:red"/></svg>',
    ].join("\n"),
  );

  expect(where(source)).toEqual(["board-colour:11", "board-colour:13", "board-colour:14"]);
});

/**
 * A class of a board's own, past its scaffold and the kit, is an addition that a post-it names by
 * its whole name, in the text after its heading.
 *
 * Scenario: a board defines the scaffold's `.note`, and classes of its own: `.chip-filter`,
 * `.bar-shell`, one inside `@media`, one of a capital letter alone over three lines and again with
 * `:hover`, one opening with `_`, one with `-` and one with `--`, two among the scaffold's classes
 * with quoted attributes, one of which holds a dot and one of which runs over two lines, `.chip`
 * beside `.chip-filter`, and `.stem`, which the heading of a post-it holds; it also names the kit's
 * `k-chip` and `is-focus`. Post-its headed as an addition name `.chip-filter`, `.nest_ed` under a
 * heading that is a block, `.lamp-2` in brackets in a post-it of two classes, and `.spaced` in one
 * whose heading comes after white space; one headed otherwise, and a note that is no post-it headed
 * as an addition, name `.other`.
 *
 * Expected behavior:
 * - each class of its own that no post-it names whole after its heading is refused, at the line
 *   that first defines it;
 * - the quoted dot is no class, and the kit's classes are no addition.
 */
test("an addition that no post-it names is refused", () => {
  const source = board(
    [
      ".note{color:var(--ink-muted)}",
      ".chip-filter{gap:var(--space-4)}",
      ".bar-shell{gap:var(--space-8)}",
      "@media (min-width:1px){.spark{gap:var(--space-4)}}",
      ".B{\ngap:var(--space-8)\n}",
      ".B:hover{gap:0}",
      "._b{gap:0}",
      ".-b{gap:0}",
      ".note[title='a.zq']{gap:0}",
      '.note[title=""]\n.x-y .note[title="c"]{gap:0}',
      ".note[title=''] .y-z .note[title='d']{gap:0}",
      ".chip{gap:0}",
      ".stem{gap:0}",
      ".--b{gap:0}",
      ".note:not(.k-chip){gap:0}",
      ".is-focus{gap:0}",
      ".nest_ed{gap:0}",
      ".lamp-2{gap:0}",
      ".other{gap:0}",
      ".spaced{gap:0}",
    ].join("\n"),
    [
      `<div class="postit"><b>${ADDITION}</b>chip-filter: opens a choice</div>`,
      `<div class="postit"><div>${ADDITION}</div>nest_ed: a block <i>inside</i></div>`,
      `<div class="note postit"><b> ${ADDITION} </b>a lamp (lamp-2)</div>`,
      `<div class="postit"><b>Note</b>other</div><div class="note"><b>${ADDITION}</b>other</div>`,
      `<div class="postit">\n  <b>${ADDITION}</b>spaced: after white space</div>`,
    ].join("\n"),
  );

  expect(where(source)).toEqual(
    [9, 10, 11, 15, 16, 19, 20, 21, 22, 23, 28].map((line) => `board-addition:${line}`),
  );
});

/**
 * A class `k-` that the kit does not define is refused, once, where the board first names it, in
 * an element's `class` or in its own `<style>`; `k-node--pending` is let through on the six
 * signed-off boards that name it alone.
 *
 * Scenario: a board's own style defines `k-glow2` and reads the kit's `k-chip`; its body names
 * the kit's `k-chip`, `k-mono` and `is-focus`, split by each ASCII space, `k-node--pending`, twice
 * `k-chip--glow`, which the kit does not define, and a later `<style>` defines it, `k-glow` by
 * single quotes, and `k-tpl` inside a template. It is read as a board of a canvas of its own, then
 * as the signed-off board `S06-Nodes`.
 *
 * Expected behavior:
 * - `k-glow2`, `k-chip--glow`, `k-node--pending`, `k-glow` and `k-tpl` are refused, at the line
 *   that first names each; `k-glow2` is no addition;
 * - read as `S06-Nodes`, the same are refused but `k-node--pending`.
 */
test("a part that the kit does not define is refused", () => {
  const source = board(
    [".k-glow2{gap:0}", ".note .k-chip{gap:0}"].join("\n"),
    [
      '<span class="k-chip">ok</span>',
      '<span class="k-chip k-chip--glow">new</span>',
      '<span class="k-node--pending k-chip--glow"></span>',
      "<i class='k-glow'>i</i>",
      '<template><i class="k-tpl"></i></template><style>.k-chip--glow{gap:0}</style>',
      '<span class="k-mono&#9;k-chip&#10;k-mono&#12;k-chip&#13;is-focus">x</span>',
    ].join("\n"),
  );

  const signedOff = "ui/design-system/canvases/system/S06-Nodes.dc.html";

  expect(faultsOf(source)).toEqual(
    [
      [7, "k-glow2"],
      [12, "k-chip--glow"],
      [13, "k-node--pending"],
      [14, "k-glow"],
      [15, "k-tpl"],
    ].map(([line, name]) => ["board-part", line, `the class \`${name}\` is no part of the kit`]),
  );
  expect(where(source, signedOff)).toEqual([7, 12, 14, 15].map((line) => `board-part:${line}`));
});

/**
 * CSS of a board that a parser cannot read is refused at its line, and the rest of the board's
 * CSS is read.
 *
 * Scenario: a board's first `<style>` writes a colour; in its body, a `<style>` leaves a block
 * open, an element's `style` closes a block that it did not open, a `<style>` holds a selector that
 * the CSS parser takes and the selector parser does not, and a last `<style>` writes a colour.
 *
 * Expected behavior:
 * - each that a parser cannot read is refused at its line, by `refused`, with the parser's reason;
 * - the colours of the first and the last `<style>` are refused at their lines.
 */
test("CSS of a board that a parser cannot read is refused at its line", () => {
  const source = board(
    ".note{color:red}",
    [
      "<style>.a{color:red",
      "</style>",
      '<i style="color:red;}">i</i>',
      "<style>",
      ".c:: {gap:0}</style>",
      "<style>.d{color:red}</style>",
    ].join("\n"),
  );

  expect(faultsOf(source)).toEqual([
    ["board-colour", 7, "`color` is a colour of the board's own, red"],
    ["refused", 10, "the board's CSS cannot be read: Unclosed block"],
    ["refused", 12, "the board's CSS cannot be read: Unexpected }"],
    ["refused", 14, "the board's CSS cannot be read: Expected a pseudo-class or pseudo-element."],
    ["board-colour", 15, "`color` is a colour of the board's own, red"],
  ]);
});

/** Runs the check `boards` in a small repository of one board: how it exits, and its lines. */
function lint(text: string): [number | null, string[]] {
  const root = holding({
    [TABLE]: readFileSync(new URL(TABLE, ROOT), "utf8"),
    [GENERATED.sheet]: readFileSync(new URL(GENERATED.sheet, ROOT), "utf8"),
    [SMALL]: text,
  });
  taking(root, "boards.ts");
  const [status, lines] = run(root, "boards.ts");
  return [status, lines];
}

/**
 * The check `boards` prints each fault in the form that GitHub reads, with its mend, and exits 1;
 * with none, it prints nothing and exits 0.
 *
 * Scenario: the check runs in a small repository whose one board writes a colour of its own, then
 * in one whose board reads a design token.
 *
 * Expected behavior:
 * - the first exits 1, with one line: the fault at its line, by `board-colour`, with its mend;
 * - the second exits 0, and prints nothing.
 */
test("the check `boards` prints each fault with its mend, and exits 1 while one remains", () => {
  const faulty = lint(board(".note{color:red}", ""));
  const clean = lint(board(".note{color:var(--ink)}", ""));

  expect(faulty).toEqual([
    1,
    [
      `::error file=ui/design-system/canvases/small/a.dc.html,line=7,endLine=7,title=board-colour::\`color\` is a colour of the board's own, red%0A  help: ${MENDS["board-colour"]}`,
    ],
  ]);
  expect(clean).toEqual([0, []]);
});
