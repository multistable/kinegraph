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
// A table of design tokens, its contrast pairs, a kit or a folder of leaves that does not exist is
// said so. A table that is refused is said, reason by reason: each field that its schema refuses;
// once the schema takes the table, each disagreement between its fields; and once none remains,
// each font or licence file that it names and that is missing, then each contrast pair that is
// refused, then a kit that the CSS parser cannot read. Nothing is written, and it exits 1. With
// `--check`, a stale file and a reason are each a line in the form that GitHub reads,
// `::error file=<path>,line=<n>,…,title=<what>::<what is wrong>`, at the file that holds it: a
// missing source at its own path, the table's reasons and its missing files at the table, the
// pairs' reasons at `contrast.json`, each at its first line, and the kit's at its line of
// `kit.css`. `cargo xtask verify` reads them as findings.
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";

import { COMMAND, generate } from "./src/files.ts";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../", import.meta.url);

/** Returns a finding in the form that GitHub reads, at a line of a file, the first by default. */
function finding(path: string, title: string, says: string, help: string, line = 1): string {
  return `::error file=${path},line=${line},endLine=${line},title=${title}::${says}%0A  help: ${help}`;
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
    ? outcome.faults.map(({ path, line, says }) =>
        check
          ? finding(
              path,
              "refused",
              says,
              "change the sources as the design system's README says",
              line,
            )
          : `refused: ${says}`,
      )
    : (await Promise.all(outcome.files.map(({ path, text }) => renew(check, path, text)))).flat();
if (outcome.kind === "refused") {
  process.exitCode = 1;
}
for (const line of said) {
  // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
  console.log(line);
}
