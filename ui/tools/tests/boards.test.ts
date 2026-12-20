// SPDX-License-Identifier: Apache-2.0
// The check `boards`: the signed-off boards pass it, each fault planted in a small board is refused
// at its line, by its design rule, CSS that a parser cannot read is refused at its line, a
// repository with no table or no stylesheet is refused, and the program says each fault and how it
// exits.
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

import { ADDITION, boardFaults, type Fault, MENDS, type System } from "../src/boards.ts";
import { boards, type Drawn, drawnWith, GENERATED } from "../src/files.ts";
import { read } from "../src/table.ts";

const ROOT = new URL("../../../", import.meta.url);
const TABLE = "ui/design-system/foundations/tokens.json";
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

/** Returns each fault as its title and its line. */
function where(faults: readonly Fault[]): string[] {
  return faults.map(({ title, line }) => `${title}:${line}`);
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
    boardFaults(text, SYSTEM).map(({ title, line, says }) => `${path}:${line}: [${title}] ${says}`),
  );

  expect(found.filter(({ path }) => path.includes("/canvases/system/"))).toHaveLength(18);
  expect(faults).toEqual([]);
});

/**
 * A repository with no table or no stylesheet is refused, and says each that does not exist.
 *
 * Scenario: the system is read in a small repository with neither, with the stylesheet alone, with
 * the table alone, and with both, the table one that is refused.
 *
 * Expected behavior:
 * - with both missing, it is refused with a reason for each, the table's first;
 * - with one missing, it is refused with that one's reason alone;
 * - with both, it is refused with each reason that the table is refused.
 */
test("a repository with no table or no stylesheet is refused, and says each that does not exist", () => {
  const roots = [holding({}), holding({ [GENERATED.sheet]: "" }), holding({ [TABLE]: "{}" })];

  const said = roots.map((root) => drawnWith(root));
  const refused = drawnWith(holding({ [TABLE]: "{}", [GENERATED.sheet]: "" }));

  expect(said).toEqual([
    { kind: "refused", faults: [`${TABLE} does not exist`, `${GENERATED.sheet} does not exist`] },
    { kind: "refused", faults: [`${TABLE} does not exist`] },
    { kind: "refused", faults: [`${GENERATED.sheet} does not exist`] },
  ]);
  expect(refused.kind).toBe("refused");
  expect(refused).toEqual(read("{}"));
});

/**
 * A board that does not link the canvas's stylesheet, or that links or reaches anything else, is
 * refused, as a browser reads its HTML and its CSS.
 *
 * Scenario: a board links a sheet on the web, a script by `http:`, a script of no address, a sheet
 * and a script by other quotes or none, and no canvas's stylesheet; its CSS imports a sheet, reads
 * an image, a quoted image, a font and a namespace by `url()`, and parts of itself by `url(#…)`;
 * its body leads by SVG's `xlink:href`, by an image's address on the web or of its own, by
 * `srcset`, `poster`, `data`, `action`, `formaction` and `ping`, inside a template, and by an
 * element's own `style`, and it holds the canvas's script with no `./`, an address in its text,
 * a link to the sheet that loads nothing, and SVG's own namespace. A second board links the sheet
 * by `rel` among other words and by `./`; a third links nothing but the sheet by `<a>`.
 *
 * Expected behavior:
 * - the missing sheet is said on line 1, and each link and address at its line;
 * - a part of the board itself, the canvas's script, the text, the namespace and `<a>`'s address
 *   are not;
 * - the second board has no fault, and the third does not link the sheet.
 */
test("a board that links anything but the canvas's stylesheet is refused", () => {
  const source = board(
    [
      '@import "other.css";',
      ".sheet{filter:url(#deutan)}",
      ".cell{background-image:url(cell.png)}",
      `.note{filter:url("#protan") url('#tritan');background:url("x.png")}`,
      "@font-face{src:url(f.woff2)}",
      "@namespace svg url(https://example.org/ns);",
    ].join("\n"),
    [
      '<svg xmlns="http://www.w3.org/2000/svg"><use xlink:href="sprite.svg#a"/><use href="#a"/></svg>',
      '<img src="//example.org/a.png"><img src="https://www.w3.org/Icons/w3c_home.png"><img src="cell.png">',
      '<img srcset="ds/kinegraph/kinegraph.css 1x"><video poster="p.png"></video><object data="d.svg"></object>',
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
  const linked = board(
    "",
    "",
    '<link rel="preload stylesheet" href="./ds/kinegraph/kinegraph.css">',
  );
  const unlinked = board("", '<a href="ds/kinegraph/kinegraph.css">sheet</a>', "");

  expect(where(boardFaults(source, SYSTEM))).toEqual(
    [1, 5, 5, 5, 5, 5, 7, 9, 10, 11, 12, 15, 16, 16, 16, 17, 17, 17, 18, 18, 18, 19, 19].map(
      (line) => `board-links:${line}`,
    ),
  );
  expect([boardFaults(linked, SYSTEM), where(boardFaults(unlinked, SYSTEM))]).toEqual([
    [],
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
 * design token's, through a board's own custom property and as a design token's fallback; sizes
 * off the type scale, through a board's own custom property, in `rem`, by `calc()` and `min()`, as
 * a design token's fallback, and as SVG's attributes. A `<style>` with an attribute of its own
 * holds a colour. Its other styles read design tokens, inherit a face, name parts of the board by
 * `url(#…)`, write `transparent`, `currentcolor`, `unset` and a colour's name as a string, take a
 * size of the scale before a line height with or without spaces and before `!important`, and hide
 * a colour in a comment. One block, and one element's `style`, start a line of their own.
 *
 * Expected behavior:
 * - each is refused at its line, by `board-colour`, `board-face` or `board-size`, each colour once;
 * - the text `#ffb23d`, the design tokens, the inherited face, the names of parts, `transparent`,
 *   `currentcolor`, `unset`, the string, the sizes of the scale and the comment are not.
 */
test("a colour, a face or a size of a board's own is refused", () => {
  const source = board(
    [
      ".note{color:#ffb23d}",
      ".prose{color:red;font:400 12px/1.45 var(--font-text)}",
      ".cell{background:rgb(0 0 0)}",
      '.refs{font-family:"Inter", sans-serif}',
      ".row{font-size:15px}",
      ".cell{background:#fff;border:1px solid #0a0a0a;outline:1px solid #ffb23dff}",
      ".refs{background:hsl(0 0% 0%);border:1px solid hsla(0 0% 0% / 1);outline:1px solid hwb(0 0% 0%)}",
      ".refs{box-shadow:0 0 lab(0 0 0);text-decoration:underline lch(0 0 0);column-rule:1px solid oklab(0 0 0)}",
      ".refs{text-shadow:0 0 oklch(0 0 0);border-image:linear-gradient(color(srgb 0 0 0), red) 1;border-top:1px solid rgba(0 0 0 / 1)}",
      ".note{fill:red;stroke:red;background-color:red;border-color:red;border-top-color:red;outline-color:red;caret-color:red;accent-color:red}",
      ".sheet{filter:url(#ad) url(#beefy);font-family:inherit}",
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
      '.prose{color:unset;color:currentcolor;background:transparent;content:"red"}',
      ".prose{font:400 12px var(--font-text) !important;font:400 12px / 10px var(--font-text);font:400 12px/1.45 var(--font-text)}",
    ].join("\n"),
    [
      '<span style="font:700 9px/1 var(--font-mono);color:var(--ink)">#ffb23d</span>',
      '<span\nstyle="color:red">x</span>',
      '<div style="background:white"></div><div style="border:1px solid black"></div><div style="box-shadow:0 0 2px black"></div>',
      '<svg><circle fill="#ff0000"/><text font-size="9">x</text><stop stop-color="red"/><rect fill="url(#hatch)"/></svg>',
      "<i style='color:red;font-size:9px'>i</i>",
      '<style type="text/css">.note{color:red}</style>',
    ].join("\n"),
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual([
    ...[7, 8, 9].map((line) => `board-colour:${line}`),
    "board-face:10",
    "board-size:11",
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
    "board-colour:41",
    "board-size:41",
    "board-colour:42",
  ]);
});

/**
 * A design token that the stylesheet does not declare is refused, unless the board declares it.
 *
 * Scenario: a board reads `--ink`, which the stylesheet declares, `--glow` and `--y`, which nothing
 * declares, `--map`, which the stylesheet's selector `.k-node--map:` holds as no design token,
 * `---x`, a fallback's `--glow2`, `--Space-4` in another case than the stylesheet's, and in an SVG
 * attribute `--nope`; and `--gap`, `--x`, `--col-2` and `--gap_s`, which the board declares.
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
      ".cell{gap:var(--Space-4)}",
    ].join("\n"),
    '<svg><rect fill="var(--nope)"/></svg>',
  );

  expect(boardFaults(source, SYSTEM).map(({ title, line, says }) => [title, line, says])).toEqual(
    [
      [9, "--glow"],
      [10, "--y"],
      [10, "--map"],
      [12, "---x"],
      [12, "--glow2"],
      [13, "--Space-4"],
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
 * with quoted attributes, one of which holds a dot, `.chip` beside `.chip-filter`, and `.stem`,
 * which the heading of a post-it holds; it also names the kit's `k-chip` and `is-focus`. Post-its
 * headed as an addition name `.chip-filter`, `.nested` under a heading that is a block, and
 * `.lamp-x` in a post-it of two classes; one headed otherwise names `.other`.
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
      '.note[title=""] .x-y .note[title="c"]{gap:0}',
      ".note[title=''] .y-z .note[title='d']{gap:0}",
      ".chip{gap:0}",
      ".stem{gap:0}",
      ".--b{gap:0}",
      ".note:not(.k-chip){gap:0}",
      ".is-focus{gap:0}",
      ".nested{gap:0}",
      ".lamp-x{gap:0}",
      ".other{gap:0}",
    ].join("\n"),
    [
      `<div class="postit"><b>${ADDITION}</b>chip-filter: opens a choice</div>`,
      `<div class="postit"><div>${ADDITION}</div>nested: a block <i>inside</i></div>`,
      `<div class="note postit"><b> ${ADDITION} </b>lamp-x, a lamp</div>`,
      '<div class="postit"><b>Note</b>other</div>',
    ].join("\n"),
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual(
    [9, 10, 11, 15, 16, 18, 19, 20, 21, 22, 27].map((line) => `board-addition:${line}`),
  );
});

/**
 * A class `k-` that the kit does not define is refused, once, where the board first names it, in
 * an element's `class` or in its own `<style>`.
 *
 * Scenario: a board's own style defines `k-glow2` and reads the kit's `k-chip`; its body names
 * the kit's `k-chip`, `k-mono` and `is-focus`, the signed-off `k-node--pending`, twice
 * `k-chip--glow`, which the kit does not define, `k-glow` by single quotes, and `k-tpl` inside a
 * template.
 *
 * Expected behavior:
 * - `k-glow2`, `k-chip--glow`, `k-glow` and `k-tpl` alone are refused, at the line that first
 *   names each; `k-glow2` is no addition.
 */
test("a part that the kit does not define is refused", () => {
  const source = board(
    [".k-glow2{gap:0}", ".note .k-chip{gap:0}"].join("\n"),
    [
      '<span class="k-chip">ok</span>',
      '<span class="k-chip k-chip--glow">new</span>',
      '<span class="k-node--pending k-chip--glow"></span>',
      "<i class='k-glow'>i</i>",
      '<template><i class="k-tpl"></i></template>',
      '<span class="is-focus k-mono">x</span>',
    ].join("\n"),
  );

  expect(boardFaults(source, SYSTEM).map(({ title, line, says }) => [title, line, says])).toEqual(
    [
      [7, "k-glow2"],
      [12, "k-chip--glow"],
      [14, "k-glow"],
      [15, "k-tpl"],
    ].map(([line, name]) => ["board-part", line, `the class \`${name}\` is no part of the kit`]),
  );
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

  expect(boardFaults(source, SYSTEM).map(({ title, line, says }) => [title, line, says])).toEqual([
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
      "ui/design-system/canvases/small/a.dc.html": text,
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
