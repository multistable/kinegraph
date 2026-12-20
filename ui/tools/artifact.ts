// SPDX-License-Identifier: Apache-2.0
// Builds the files of the claude.ai Design System artifact from the repository.
//
// Run from the repository's root, from which a folder or a file given relative is read. Its words
// take one of three forms, and it refuses any others:
//
// - `pnpm --dir ui run artifact --hash` prints the hash of what the artifact shows, then the hash of
//   each file by its path. A published copy whose `project/sync.json` holds another hash is stale;
// - `pnpm --dir ui run artifact <folder>` writes each file under `<folder>/project/`, as a publish of
//   the artifact takes them, and prints how many. A first word that opens with `--` is no folder;
// - `pnpm --dir ui run artifact <folder> --index <file>` does the same, and keeps the own fields of
//   the live index, the artifact's `project/design-system.json` as its page holds it, read just
//   before.
import { readFileSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { artifact, hash, hashes } from "./src/artifact.ts";
import { artifactSources } from "./src/files.ts";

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
  if (first === undefined || first.startsWith("--") || rest.length > 0) {
    return undefined;
  }
  if (option === undefined) {
    return { form: "<folder>", folder: first };
  }
  return option === "--index" && file !== undefined
    ? { form: "<folder> --index <file>", folder: first, file }
    : undefined;
}

const words = formOf(process.argv.slice(2));
if (words === undefined) {
  throw new Error(
    "give the folder to write the files in, with `--index <file>` or not; or `--hash`",
  );
}
const parts = artifact(artifactSources(ROOT), {
  at: new Date().toISOString().replace(/\.\d+Z$/u, "Z"),
  live:
    words.form === "<folder> --index <file>"
      ? JSON.parse(readFileSync(given(words.file), "utf8"))
      : undefined,
});
let said = [hash(parts), ...hashes(parts)];
if (words.form !== "--hash") {
  const project = join(given(words.folder), "project");
  for (const { path, body } of parts) {
    const file = join(project, path);
    // oxlint-disable-next-line eslint/no-await-in-loop -- the cover is written after what it shows, and the index last
    await mkdir(dirname(file), { recursive: true });
    // oxlint-disable-next-line eslint/no-await-in-loop -- as above
    await writeFile(file, body);
  }
  said = [`${parts.length} files under ${project}`];
}
for (const line of said) {
  // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
  console.log(line);
}
