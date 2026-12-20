// SPDX-License-Identifier: Apache-2.0
// Builds the files of the claude.ai Design System artifact from the repository.
//
// Run from the repository's root, from which a folder or a file given relative is read. Its words
// take one of three forms, and it refuses any others:
//
// - `pnpm --dir ui run artifact --hash` prints the hash of what the artifact shows, then the hash of
//   each file by its path. A published copy whose `project/sync.json` holds another hash is stale;
// - `pnpm --dir ui run artifact <folder>` writes each file under `<folder>/project/`, as a publish of
//   the artifact takes them, and prints how many. A first word that is empty or opens with `-` is
//   no folder: a folder so named is given with `./` before it. A `<folder>/project` that exists is
//   refused: the program writes only into a `project/` that it makes, so that no file of an
//   earlier build stands beside the new ones;
// - `pnpm --dir ui run artifact <folder> --index <file>` does the same, and keeps the own fields of
//   the live index, the artifact's `project/design-system.json` as its page holds it, read just
//   before.
import { existsSync, readFileSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { artifact, hash, hashes, liveIndex, type LiveIndex } from "./src/artifact.ts";
import { artifactSources } from "./src/files.ts";
import { record } from "./src/json.ts";

/** The repository's root, from which every source is read. */
const ROOT = new URL("../../", import.meta.url);

/**
 * Returns a path that the person gave, from the repository's root. pnpm tells a program where it
 * was called from, but `pnpm --dir ui run` calls pnpm again in `ui/`, which tells it `ui/`.
 */
function given(path: string): string {
  return resolve(fileURLToPath(ROOT), path);
}

/** The program's words, read once into the one of its three forms that they take. */
type Words =
  | { readonly form: "--hash" }
  | { readonly form: "<folder>"; readonly folder: string }
  | { readonly form: "<folder> --index <file>"; readonly folder: string; readonly file: string };

/** Returns the form that the words take, or nothing where they take none of the three. */
function formOf(words: readonly string[]): Words | undefined {
  const [first, option, file, ...rest] = words;
  if (first === "--hash" && option === undefined) {
    return { form: "--hash" };
  }
  if (first === undefined || first === "" || first.startsWith("-") || rest.length > 0) {
    return undefined;
  }
  if (option === undefined) {
    return { form: "<folder>", folder: first };
  }
  return option === "--index" && file !== undefined
    ? { form: "<folder> --index <file>", folder: first, file }
    : undefined;
}

/** Returns a field of an object read from JSON as JSON writes it, or says that it is missing. */
function asWritten(field: unknown): string {
  return field === undefined ? "missing" : JSON.stringify(field);
}

/** Says what a value read from JSON holds: an object's `v` and `layout`, a list, or the value. */
function held(value: unknown): string {
  const fields = record(value);
  if (fields !== undefined) {
    return `an object whose \`v\` is ${asWritten(fields.v)} and whose \`layout\` is ${asWritten(fields.layout)}`;
  }
  return Array.isArray(value) ? "a list" : `the value ${JSON.stringify(value)}`;
}

/** Returns the live index that a file holds, or refuses a file that holds none, writing nothing. */
function liveIn(file: string): LiveIndex {
  const value: unknown = JSON.parse(readFileSync(given(file), "utf8"));
  const live = liveIndex(value);
  if (live === undefined) {
    throw new Error(
      `${given(file)} holds no index of the artifact, but ${held(value)}: give the live \`project/design-system.json\``,
    );
  }
  return live;
}

/** Returns the folder's `project/`, or refuses one that exists, emptying nothing. */
function unused(folder: string): string {
  const project = join(given(folder), "project");
  if (existsSync(project)) {
    throw new Error(
      `${project} exists, and this program writes only into a \`project/\` that it makes, so that no file of an earlier build stands beside the new ones: give a folder that holds no \`project/\`, or remove it`,
    );
  }
  return project;
}

const words = formOf(process.argv.slice(2));
if (words === undefined) {
  throw new Error(
    "give the folder to write the files in, with `--index <file>` or not; or `--hash`",
  );
}
const project = words.form === "--hash" ? undefined : unused(words.folder);
const files = artifact(artifactSources(ROOT), {
  at: new Date().toISOString().replace(/\.\d+Z$/u, "Z"),
  live: words.form === "<folder> --index <file>" ? liveIn(words.file) : undefined,
});
let said = [hash(files), ...hashes(files)];
if (project !== undefined) {
  await Promise.all(
    files.map(async ({ path, body }) => {
      const file = join(project, path);
      await mkdir(dirname(file), { recursive: true });
      await writeFile(file, body);
    }),
  );
  said = [`${files.length} files under ${project}`];
}
for (const line of said) {
  // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
  console.log(line);
}
