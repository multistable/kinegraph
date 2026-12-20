// SPDX-License-Identifier: Apache-2.0
// Writes the design system's generated files from its sources: the canvas's design tokens and
// stylesheet, in `ui/design-system/canvas/kit/`, and three pages.
//
// Run from the repository's root:
//
// - `pnpm --dir ui run gen` writes each file that is stale, and prints `wrote <path>`;
// - with `--check` it writes nothing, prints each stale file with the command that mends it, and
//   exits 1.
//
// It takes no other word: given one, or a word after `--check`, it writes nothing, says what it
// takes, and exits 1.
//
// A table of design tokens, its contrast pairs or a kit that does not exist is said so. A table
// that is refused is said, reason by reason: each field that its schema refuses; once the schema
// takes the table, each disagreement between its fields; and once none remains, each font or
// licence file that it names and that is missing, then each contrast pair that is refused.
// Nothing is written, and it exits 1. With
// `--check`, a stale file and a reason are each a line in the form that GitHub reads,
// `::error file=<path>,line=1,…,title=<what>::<what is wrong>`, so that `cargo xtask verify` reads
// them as findings.
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";

import { COMMAND, generate } from "./src/files.ts";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../", import.meta.url);

/** The table of design tokens, which a refusal names. */
const TABLE = "ui/design-system/foundations/tokens.json";

/** Returns a finding in the form that GitHub reads, at the first line of a file. */
function finding(path: string, title: string, says: string, help: string): string {
  return `::error file=${path},line=1,endLine=1,title=${title}::${says}%0A  help: ${help}`;
}

/** Writes a file where it is stale, or with `check` only finds that it is. Returns what it says. */
async function renew(check: boolean, path: string, text: string): Promise<string[]> {
  const place = new URL(path, ROOT);
  const committed = existsSync(place) ? await readFile(place, "utf8") : undefined;
  if (committed === text) {
    return [];
  }
  if (check) {
    process.exitCode = 1;
    const help = `run \`${COMMAND}\`, and commit what it writes`;
    return [finding(path, "stale", "the file is not what its sources write", help)];
  }
  await mkdir(new URL(".", place), { recursive: true });
  await writeFile(place, text);
  return [`wrote ${path}`];
}

const words = process.argv.slice(2);
const check = words.length === 1 && words[0] === "--check";
if (!check && words.length > 0) {
  throw new Error("give nothing, which writes the files, or `--check`");
}
const outcome = await generate(ROOT);
const said =
  outcome.kind === "refused"
    ? outcome.faults.map((fault) =>
        check
          ? finding(
              TABLE,
              "refused",
              fault,
              "change the sources as the design system's README says",
            )
          : `refused: ${fault}`,
      )
    : (await Promise.all(outcome.files.map(({ path, text }) => renew(check, path, text)))).flat();
if (outcome.kind === "refused") {
  process.exitCode = 1;
}
for (const line of said) {
  // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
  console.log(line);
}
