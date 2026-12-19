// SPDX-License-Identifier: Apache-2.0
// Writes the design system's generated files from its sources: the canvas kit.
//
// Run from the repository's root:
//
// - `pnpm --dir ui run gen` writes each file that is stale, and prints `wrote <path>`;
// - with `--check` it writes nothing, prints `stale <path>` with the command that mends it, and
//   exits 1.
//
// A table of design tokens that the Design System artifact would not take whole is refused: each
// reason is printed, nothing is written, and it exits 1.
import { existsSync } from "node:fs";
import { mkdir, readFile, writeFile } from "node:fs/promises";

import { COMMAND, generate } from "./src/files.ts";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../", import.meta.url);

/** Writes a file where it is stale, or with `check` only finds that it is. Returns what it says. */
async function renew(check: boolean, path: string, text: string): Promise<string[]> {
  const place = new URL(path, ROOT);
  const committed = existsSync(place) ? await readFile(place, "utf8") : undefined;
  if (committed === text) {
    return [];
  }
  if (check) {
    process.exitCode = 1;
    return [`stale ${path}: run \`${COMMAND}\`, and commit what it writes`];
  }
  await mkdir(new URL(".", place), { recursive: true });
  await writeFile(place, text);
  return [`wrote ${path}`];
}

if (import.meta.main) {
  const words = process.argv.slice(2);
  const check = words.length === 1 && words[0] === "--check";
  if (!check && words.length > 0) {
    throw new Error("give nothing, which writes the files, or `--check`");
  }
  const outcome = generate(ROOT);
  const said =
    outcome.kind === "refused"
      ? outcome.faults.map((fault) => `refused: ${fault}`)
      : (await Promise.all(outcome.files.map(({ path, text }) => renew(check, path, text)))).flat();
  if (outcome.kind === "refused") {
    process.exitCode = 1;
  }
  for (const line of said) {
    // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
    console.log(line);
  }
}
