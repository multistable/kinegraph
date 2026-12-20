// SPDX-License-Identifier: Apache-2.0
// The check `boards`: the signed-off boards pass it, each fault planted in a small board is refused
// at its line, by its design rule, a repository with no table or no stylesheet is refused, and the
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

/** Returns each fault as its design rule's word and its line. */
function where(faults: readonly Fault[]): string[] {
  return faults.map(({ rule, line }) => `${rule}:${line}`);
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
    boardFaults(text, SYSTEM).map(({ rule, line, says }) => `${path}:${line}: [${rule}] ${says}`),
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
 * A board that does not link the canvas's stylesheet, or that links or reaches anything else, is refused.
 *
 * Scenario: a board links a sheet on the web, a script by `http:` and a script of no address,
 * imports another sheet, and reads an image by its address; it also reads parts of itself by
 * `url(#…)`, quoted or not, draws an SVG in its own namespace, and runs a script of its own before
 * an image.
 *
 * Expected behavior:
 * - the missing sheet is said on line 1;
 * - each link, each address, the import and the `url()` are each said at their line;
 * - a `url(#…)` of a part of the board itself, the namespace and the image are not.
 */
test("a board that links anything but the canvas's stylesheet is refused", () => {
  const source = board(
    [
      '@import "other.css";',
      ".sheet{filter:url(#deutan)}",
      ".cell{background-image:url(cell.png)}",
      `.note{filter:url("#protan") url('#tritan')}`,
    ].join("\n"),
    '<svg xmlns="http://www.w3.org/2000/svg"></svg><script>let x</script><img src="cell.png">',
    '<link rel="stylesheet" href="https://example.org/fonts.css"><script src="http://example.org/x.js"></script><script src=""></script>',
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual([
    "board-links:1",
    ...Array.from({ length: 5 }, () => "board-links:5"),
    "board-links:7",
    "board-links:9",
  ]);
});

/** Returns a fault of `board-colour` at the line given, as many times as given. */
function colours(line: number, count: number): string[] {
  return Array.from({ length: count }, () => `board-colour:${line}`);
}

/**
 * A colour, a face or a size of a board's own is refused, where a design token's is not.
 *
 * Scenario: a board's styles write hex colours of three, six and eight digits, a named colour in
 * each property of colour, each function of colour in a property of another kind, a face by its
 * name or after a design token's, and sizes off the type scale, one of a single digit; its other
 * styles read design tokens, inherit a face, name parts of the board by `url(#…)`, and hide a
 * colour in a comment. One block, and one element's `style`, start a line of their own.
 *
 * Expected behavior:
 * - each is refused at its line, by `board-colour`, `board-face` or `board-size`;
 * - the text `#ffb23d`, the design tokens, the inherited face, a size of the scale with or without
 *   its line height, the names of parts and the comment are not.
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
    ].join("\n"),
    '<span style="font:700 9px/1 var(--font-mono);color:var(--ink)">#ffb23d</span>\n<span\nstyle="color:red">x</span>',
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual([
    "board-colour:7",
    "board-colour:8",
    "board-colour:9",
    "board-face:10",
    "board-size:11",
    ...colours(12, 3),
    ...colours(13, 3),
    ...colours(14, 3),
    ...colours(15, 3),
    ...colours(16, 8),
    "board-face:18",
    "board-size:19",
    "board-size:19",
    "board-colour:21",
    "board-colour:23",
    "board-size:27",
    "board-colour:29",
  ]);
});

/**
 * A design token that the stylesheet does not declare is refused, unless the board declares it.
 *
 * Scenario: a board reads `--ink`, which the stylesheet declares, `--glow` and `--y`, which nothing
 * declares, `--map`, which the stylesheet's selector `.k-node--map:` holds as no design token, and
 * `--gap` and `--x`, which the board declares.
 *
 * Expected behavior:
 * - `--glow`, `--y` and `--map` alone are refused, each at its line.
 */
test("a design token that the stylesheet does not declare is refused", () => {
  const source = board(
    [
      ".sheet{--gap:8px;gap:var(--gap)}",
      ".note{color:var(--ink)}",
      ".prose{color:var(--glow)}",
      ".cell{--x:8px;gap:var(--x);margin:var(--y);padding:var(--map)}",
    ].join("\n"),
    "",
  );

  expect(boardFaults(source, SYSTEM).map(({ rule, line, says }) => [rule, line, says])).toEqual([
    ["board-token", 9, "--glow is no design token of the stylesheet"],
    ["board-token", 10, "--y is no design token of the stylesheet"],
    ["board-token", 10, "--map is no design token of the stylesheet"],
  ]);
});

/**
 * A class of a board's own, past its scaffold, is an addition that a post-it must name.
 *
 * Scenario: a board defines the scaffold's `.note`, and classes of its own: `.chip-filter`,
 * `.bar-shell`, one inside `@media`, one of a capital letter alone over three lines and again with
 * `:hover`, one opening with `_` and one with `-`, and two among the scaffold's classes with quoted
 * attributes, one of which holds a dot; a post-it headed as an addition names `.chip-filter` alone.
 *
 * Expected behavior:
 * - each class of its own but `.chip-filter` is refused, at the line that first defines it;
 * - the quoted dot is no class.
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
    ].join("\n"),
    `<div class="postit"><b>${ADDITION}</b>chip-filter: a chip that opens a choice</div>`,
  );

  expect(where(boardFaults(source, SYSTEM))).toEqual(
    [9, 10, 11, 15, 16, 18, 19].map((line) => `board-addition:${line}`),
  );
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
