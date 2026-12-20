// SPDX-License-Identifier: Apache-2.0
// The check `boards`: the signed-off boards pass it, each fault planted in a small board is refused
// at its line, by its design rule, CSS that a parser cannot read is refused at its line, and the
// program says each fault and how it exits.
import { spawnSync } from "node:child_process";
import {
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterAll, expect, test } from "vitest";

import { ADDITION, boardFaults, MENDS, type System } from "../src/boards.ts";
import { boards, type Drawn, drawnWith, GENERATED } from "../src/files.ts";

const ROOT = new URL("../../../", import.meta.url);
const TABLE = "ui/design-system/foundations/tokens.json";
/** A board of a canvas of its own, which no departure of the signed-off canvas names. */
const SMALL = "ui/design-system/canvases/small/a.dc.html";
const made: string[] = [];

afterAll(() => {
  for (const root of made) {
    rmSync(root, { recursive: true, force: true });
  }
});

/** The system as the repository holds it: the canvas's stylesheet, and the type scale. */
const SYSTEM = systemOf(drawnWith(ROOT));

/** Returns the system drawn, or throws, saying why it cannot be read. */
function systemOf(drawn: Drawn): System {
  if (drawn.kind === "refused") {
    throw new Error(`the system cannot be read: ${drawn.faults.join("; ")}`);
  }
  return drawn.system;
}

/** Returns the root of a small repository that holds the files given, and nothing else. */
function holding(files: Readonly<Record<string, string>>): URL {
  const root = mkdtempSync(join(tmpdir(), "kinegraph-boards-"));
  made.push(root);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return pathToFileURL(`${root}/`);
}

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

/** Returns each fault of a board, at the path given or else `SMALL`, as its title and its line. */
function where(source: string, path = SMALL): string[] {
  return boardFaults(path, source, SYSTEM).map(({ title, line }) => `${title}:${line}`);
}

/** Returns each fault of a board at `SMALL`: its title, its line and what it says. */
function faultsOf(source: string): (string | number)[][] {
  return boardFaults(SMALL, source, SYSTEM).map(({ title, line, says }) => [title, line, says]);
}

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

/** Returns a fault of the title given at the line given, as many times as given. */
function times(title: string, line: number, count: number): string[] {
  return Array.from({ length: count }, () => `${title}:${line}`);
}

/**
 * A colour, a face or a size of a board's own is refused, where a design token's is not, wherever
 * CSS reads one.
 *
 * Scenario: a board's styles write colours in hex, by name and by each function of colour, in
 * properties of colour and of other kinds, in a board's own custom property, nested in another
 * function, and in an element's own `style`, quoted either way; faces by name, in a list, after a
 * design token's, before one in a `font` and after one there, through a board's own custom property
 * and as a design token's fallback; sizes off the type scale, through a board's own custom
 * property, in `rem`, by `calc()` and `min()`, as a design token's fallback, and as SVG's
 * attributes, each of colour, face and size; a face as a CSS-wide keyword among others, and as a
 * design token of a colour; a size by a property in capitals. A `<style>` with an attribute of its
 * own holds a colour. Its other styles read design tokens, a size and a face by `var()` in either
 * case, give each CSS-wide keyword as a face or a size, name parts of the board by `url(#…)`, write
 * `transparent` in either case, `currentcolor`, `unset` and a colour's name as a string, take a
 * size of the scale before a line height with or without spaces and before `!important`, and hide a
 * colour in a comment, and a face's design token after one in SVG's attribute. An HTML element has
 * SVG's attributes of colour. One block, and one element's `style`, start a line of their own.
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
      ".prose{color:light-dark(red, blue);background:color-mix(in srgb, red, var(--ink))}",
      ".prose{font:400 12px var(--font-text), serif;font-family:var(--font-text, Inter);font-size:var(--ink, 9px)}",
      '.prose{color:unset;color:currentcolor;background:transparent;content:"red";border-color:TRANSPARENT}',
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
    ...times("board-colour", 30, 3),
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
    ].map(([line, name]) => ["board-token", line, `${name} is no design token of the stylesheet`]),
  );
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
 * heading that is a block, and `.lamp-2` in brackets in a post-it of two classes; one headed
 * otherwise, and a note that is no post-it headed as an addition, name `.other`.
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
    ].join("\n"),
    [
      `<div class="postit"><b>${ADDITION}</b>chip-filter: opens a choice</div>`,
      `<div class="postit"><div>${ADDITION}</div>nest_ed: a block <i>inside</i></div>`,
      `<div class="note postit"><b> ${ADDITION} </b>a lamp (lamp-2)</div>`,
      `<div class="postit"><b>Note</b>other</div><div class="note"><b>${ADDITION}</b>other</div>`,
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

/** The tools of the repository, whose program and code a small repository takes. */
const TOOLS = fileURLToPath(new URL("../", import.meta.url));

/** Runs the check `boards` in a small repository of one board: how it exits, and its lines. */
function lint(text: string): [number | null, string[]] {
  const root = fileURLToPath(
    holding({
      [TABLE]: readFileSync(new URL(TABLE, ROOT), "utf8"),
      [GENERATED.sheet]: readFileSync(new URL(GENERATED.sheet, ROOT), "utf8"),
      [SMALL]: text,
    }),
  );
  cpSync(join(TOOLS, "boards.ts"), join(root, "ui/tools/boards.ts"));
  cpSync(join(TOOLS, "src"), join(root, "ui/tools/src"), { recursive: true });
  symlinkSync(join(TOOLS, "node_modules"), join(root, "ui/tools/node_modules"));
  const ran = spawnSync(process.execPath, [join(root, "ui/tools/boards.ts")], {
    encoding: "utf8",
  });
  return [ran.status, ran.stdout.split("\n").filter((line) => line !== "")];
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
