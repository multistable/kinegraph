// SPDX-License-Identifier: Apache-2.0
// The program that writes the generated files, run in a small repository of the test's own: what
// it says and how it exits when a file is stale, when the table is refused and when it is given a
// word that it does not take; the refusal of a table whose font has no file, of contrast pairs
// that name no colour of the table, and of a repository with no table, no contrast pairs, no kit
// or no folder of leaves; and how a page is laid out.
import { spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterAll, expect, test } from "vitest";

import { DESIGN, generate, GENERATED, type Outcome } from "../src/files.ts";
import { LEAF_FOLDERS } from "../src/leaves.ts";

const TOOLS = fileURLToPath(new URL("../", import.meta.url));
const TABLE = "ui/design-system/foundations/tokens.json";
const CONTRAST = "ui/design-system/foundations/contrast.json";
const KIT = "ui/design-system/components/kit.css";
const USAGE = "give nothing, which writes the files, or `--check`";
const REASON =
  "`color.tokens[0].name`: a name of up to 64 letters, digits, `-` and `_`, which a custom property takes";
const made: string[] = [];

afterAll(() => {
  for (const root of made) {
    rmSync(root, { recursive: true, force: true });
  }
});

/** Returns a small table of design tokens, with the fonts given, that is otherwise taken. */
function table(fonts: readonly unknown[] = [], name = "black"): unknown {
  return {
    name: "small",
    version: 1,
    color: {
      themes: [{ id: "light" }, { id: "dark" }],
      tokens: [{ name, value: "#000000", usage: "Raw. Black." }],
    },
    type: { fonts, families: { text: "system-ui" }, groups: [] },
    duration: { tokens: [{ name: "motion-reduced", value: "0ms", usage: "Raw. No time." }] },
  };
}

/** Returns the root of a small repository that holds the files given, and nothing else. */
function holding(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(join(tmpdir(), "kinegraph-gen-"));
  made.push(root);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

/**
 * Returns the root of a small repository: the program and its code, the folders of the leaves, with
 * no leaf, the table, no contrast pairs, a kit, and the files given.
 */
function repository(source: unknown, files: Readonly<Record<string, string>> = {}): string {
  const root = holding({
    [TABLE]: JSON.stringify(source),
    [CONTRAST]: "{}",
    [KIT]: ".k-a { gap: 0; }\n",
    ...files,
  });
  mkdirSync(join(root, "ui/tools"), { recursive: true });
  cpSync(join(TOOLS, "generate.ts"), join(root, "ui/tools/generate.ts"));
  cpSync(join(TOOLS, "src"), join(root, "ui/tools/src"), { recursive: true });
  symlinkSync(join(TOOLS, "node_modules"), join(root, "ui/tools/node_modules"));
  for (const folder of LEAF_FOLDERS) {
    mkdirSync(join(root, DESIGN, folder), { recursive: true });
  }
  return root;
}

/** Runs the program of a small repository with the words given: how it exits, and its lines. */
function run(root: string, ...words: string[]): [number | null, string[]] {
  const ran = spawnSync(process.execPath, [join(root, "ui/tools/generate.ts"), ...words], {
    encoding: "utf8",
  });
  return [ran.status, ran.stdout.split("\n").filter((line) => line !== "")];
}

/** Returns where a finding in the form that GitHub reads is, and what it is: the part before `::`. */
function where(line: string): string | undefined {
  return line.split("::")[1];
}

/** Returns what a finding in the form that GitHub reads says, without its help. */
function says(line: string): string | undefined {
  return line.split("::")[2]?.split("%0A")[0];
}

/** Returns where a finding of the given title at a line of a file is: the first, unless one is given. */
function at(path: string, title: string, line = 1): string {
  return `error file=${path},line=${line},endLine=${line},title=${title}`;
}

/**
 * A stale file is a finding of the check, which exits 1 until the files are written.
 *
 * Scenario: in a small repository with a table and no generated file, the check runs, then the
 * program writes the files, then the check runs again.
 *
 * Expected behavior:
 * - the first check exits 1, with a finding `stale` at each generated file;
 * - the program exits 0, and says each file that it wrote;
 * - the second check exits 0, and says nothing.
 */
test("a stale file is a finding, and the check exits 1 until the files are written", () => {
  const root = repository(table());
  const generated = Object.values(GENERATED);

  const [first, found] = run(root, "--check");
  const [wrote, written] = run(root);
  const [again, said] = run(root, "--check");

  expect([first, found.map((line) => where(line))]).toEqual([
    1,
    generated.map((path) => at(path, "stale")),
  ]);
  expect([wrote, written]).toEqual([0, generated.map((path) => `wrote ${path}`)]);
  expect([again, said]).toEqual([0, []]);
});

/**
 * A word that the program does not take is refused, and nothing is written.
 *
 * Scenario: in a small repository with a table, the program runs with a word that it does not
 * take, `--chekc`, then with `--check` and a word after it.
 *
 * Expected behavior:
 * - each run exits 1, says what the program takes, prints nothing, and writes nothing.
 */
test("a word that the program does not take is refused, and nothing is written", () => {
  const root = repository(table());

  const ran = [["--chekc"], ["--check", "x"]].map((words) =>
    spawnSync(process.execPath, [join(root, "ui/tools/generate.ts"), ...words], {
      encoding: "utf8",
    }),
  );

  expect(ran.map(({ status, stdout, stderr }) => [status, stdout, stderr.includes(USAGE)])).toEqual(
    [
      [1, "", true],
      [1, "", true],
    ],
  );
  expect(existsSync(join(root, "ui/design-system/canvas"))).toBe(false);
});

/**
 * A refused table is a finding at the table, and nothing is written.
 *
 * Scenario: in a small repository whose table names a colour with a space, the check runs, then the
 * program.
 *
 * Expected behavior:
 * - the check exits 1, with one finding `refused` at the table, which says the reason;
 * - the program exits 1, says the reason, and writes nothing.
 */
test("a refused table is a finding at the table, and nothing is written", () => {
  const root = repository(table([], "black ink"));

  const [checked, found] = run(root, "--check");
  const [wrote, said] = run(root);

  expect([checked, found.map((line) => where(line)), found.map((line) => says(line))]).toEqual([
    1,
    [at(TABLE, "refused")],
    [REASON],
  ]);
  expect([wrote, said]).toEqual([1, [`refused: ${REASON}`]]);
  expect(existsSync(join(root, "ui/design-system/canvas"))).toBe(false);
});

/** The font of a small table, and its file and licence as a small repository holds them. */
const FONT = { family: "Face", file: "fonts/Face.ttf", weight: "400", style: "normal" };
const FACE_FILE = { "ui/design-system/fonts/Face.ttf": "a face" };
const FACE_LICENCE = { "ui/design-system/fonts/OFL-Face.txt": "a licence" };

/** Returns what the sources write in a small repository whose table names the font, with the files given. */
function writtenWith(files: Readonly<Record<string, string>>): Promise<Outcome> {
  return generate(pathToFileURL(`${repository(table([FONT]), files)}/`));
}

/** Returns the reasons of a refusal, each with the file that holds it, and none where the files are written. */
function faultsOf(outcome: Outcome): (readonly [string, string])[] {
  return outcome.kind === "refused" ? outcome.faults.map((fault) => [fault.path, fault.says]) : [];
}

/** Returns the length of each line of prose of the index of design rules, written with the files given. */
async function prose(files: Readonly<Record<string, string>>): Promise<number[]> {
  const outcome = await generate(pathToFileURL(`${repository(table(), files)}/`));
  const written = outcome.kind === "written" ? outcome.files : [];
  return (written.find(({ path }) => path === GENERATED.rulesPage)?.text ?? "")
    .split("\n")
    .filter((line) => line !== "" && !line.startsWith("<!--") && !line.startsWith("|"))
    .map((line) => line.length);
}

/**
 * A page is laid out as the repository's options for Prettier say, as the check `layout` lays out
 * every other file.
 *
 * Scenario: the files are written from two small repositories: one with no options for Prettier,
 * and one whose options wrap prose at 40 characters.
 *
 * Expected behavior:
 * - with no options, the index of design rules says what it is on one line, of more than 40
 *   characters;
 * - with the options, every line of its prose is of 40 characters or fewer.
 */
test("a page is laid out as the repository's options for Prettier say", async () => {
  const [plain, wrapped] = await Promise.all([
    prose({}),
    prose({ ".prettierrc.yaml": "proseWrap: always\nprintWidth: 40\n" }),
  ]);

  expect([plain.some((length) => length > 40), wrapped.length > plain.length]).toEqual([
    true,
    true,
  ]);
  expect(wrapped.filter((length) => length > 40)).toEqual([]);
});

/**
 * A table whose font has no file, or no licence, is refused, and one whose font has both is written.
 *
 * Scenario: a small repository's table names one font, whose file and licence are both missing,
 * then the licence alone, then the file alone, then neither.
 *
 * Expected behavior:
 * - with both missing, the table is refused, with a reason for each;
 * - with one missing, it is refused with that one's reason alone, and nothing fails on the way;
 * - with both there, the files are written.
 */
test("a table whose font has no file is refused", async () => {
  const outcomes = await Promise.all([
    writtenWith({}),
    writtenWith(FACE_FILE),
    writtenWith(FACE_LICENCE),
    writtenWith({ ...FACE_FILE, ...FACE_LICENCE }),
  ]);

  expect(outcomes.map((outcome) => faultsOf(outcome))).toEqual([
    [
      [TABLE, "`ui/design-system/fonts/Face.ttf` does not exist"],
      [TABLE, "`ui/design-system/fonts/OFL-Face.txt` does not exist"],
    ],
    [[TABLE, "`ui/design-system/fonts/OFL-Face.txt` does not exist"]],
    [[TABLE, "`ui/design-system/fonts/Face.ttf` does not exist"]],
    [],
  ]);
  expect(outcomes.map(({ kind }) => kind)).toEqual(["refused", "refused", "refused", "written"]);
});

/**
 * Contrast pairs that name a colour that the table lacks are refused at `contrast.json`, and no file
 * is written.
 *
 * Scenario: a small repository's contrast pairs hold a text pair in a colour that its table lacks;
 * the files are written from it, then the check runs.
 *
 * Expected behavior:
 * - the generated files are refused, with one reason, which names the entry and the colour, at
 *   `contrast.json`;
 * - the check exits 1, with one finding `refused` at `contrast.json`.
 */
test("contrast pairs of no colour of the table are refused", async () => {
  const listed = JSON.stringify({ text: [{ text: "paper", beside: "black" }] });
  const root = repository(table(), { [CONTRAST]: listed });

  const outcome = await generate(pathToFileURL(`${root}/`));
  const [checked, found] = run(root, "--check");

  expect(faultsOf(outcome)).toEqual([
    [CONTRAST, "`contrast.json`: `text[0]` names `paper`, which is no colour of the table"],
  ]);
  expect([checked, found.map((line) => where(line))]).toEqual([1, [at(CONTRAST, "refused")]]);
});

/**
 * A kit that the CSS parser cannot read is refused at its line of `kit.css`, and no file is
 * written.
 *
 * Scenario: a small repository's kit, after a head of one line and an empty line, leaves the block
 * of its second rule open; the files are written from it, then the check runs.
 *
 * Expected behavior:
 * - the generated files are refused, with one reason, the CSS parser's, at `kit.css`;
 * - the check exits 1, with one finding `refused` at the line of `kit.css` where the block opens.
 */
test("a kit that the CSS parser cannot read is refused at its line", async () => {
  const root = repository(table(), {
    [KIT]: "/* The head. */\n\n.k-a { gap: 0; }\n.k-b { gap: 0;\n",
  });

  const outcome = await generate(pathToFileURL(`${root}/`));
  const [checked, found] = run(root, "--check");

  expect(faultsOf(outcome)).toEqual([[KIT, "`kit.css` cannot be read at line 4: Unclosed block"]]);
  expect([checked, found.map((line) => where(line))]).toEqual([1, [at(KIT, "refused", 4)]]);
});

/**
 * A repository with no table of design tokens, no contrast pairs, no kit or no folder of leaves is
 * refused, and says each that is missing from it.
 *
 * Scenario: the generated files are written from a small repository that holds none of them, then
 * from one that holds all but the table, all but the pairs, and all but the kit, each with the
 * folders of leaves, and from one whose table is taken and which holds all but the folder `words/`.
 *
 * Expected behavior:
 * - with all missing, it is refused with a reason for each, the table's first and the folders last;
 * - with one missing, it is refused with that one's reason alone, and nothing fails on the way.
 */
test("a repository with no table, no pairs, no kit or no folder of leaves is refused, and says each that does not exist", async () => {
  const sources = { [TABLE]: "{}", [CONTRAST]: "{}", [KIT]: ".k-a { gap: 0; }\n" };
  const folders = LEAF_FOLDERS.map((folder) => `${DESIGN}/${folder}`);
  const wordless = repository(table());
  rmSync(join(wordless, DESIGN, "words"), { recursive: true });
  const roots = [TABLE, CONTRAST, KIT].map((path) => {
    const root = holding(
      Object.fromEntries(Object.entries(sources).filter(([held]) => held !== path)),
    );
    for (const folder of folders) {
      mkdirSync(join(root, folder), { recursive: true });
    }
    return root;
  });

  const said = await Promise.all(
    [holding({}), ...roots, wordless].map(async (root) =>
      faultsOf(await generate(pathToFileURL(`${root}/`))),
    ),
  );

  expect(said).toEqual(
    [[TABLE, CONTRAST, KIT, ...folders], [TABLE], [CONTRAST], [KIT], [`${DESIGN}/words`]].map(
      (paths) => paths.map((path) => [path, `\`${path}\` does not exist`]),
    ),
  );
});
