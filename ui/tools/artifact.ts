// SPDX-License-Identifier: Apache-2.0
// Builds the files of the claude.ai Design System artifact from the repository.
//
// Run from the repository's root, from which a folder or a file given relative is read:
//
// - `pnpm --dir ui run artifact <folder> [--index <file>]` writes each file under
//   `<folder>/project/`, as a publish of the artifact takes them, and prints how many. `--index`
//   names the live `project/design-system.json`, read just before, whose own fields are kept;
// - `pnpm --dir ui run artifact --hash` prints the hash of what the artifact shows, then the hash of
//   each file by its path. A published copy whose `project/sync.json` holds another hash is stale.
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

const [first, option, live, ...rest] = process.argv.slice(2);
const hashOnly = first === "--hash" && option === undefined;
const indexed = option === undefined || (option === "--index" && live !== undefined);
if (first === undefined || rest.length > 0 || !(hashOnly || indexed)) {
  throw new Error(
    "give the folder to write the files in, with `--index <file>` or not; or `--hash`",
  );
}
const parts = artifact(artifactSources(ROOT), {
  at: new Date().toISOString().replace(/\.\d+Z$/u, "Z"),
  live: live === undefined ? undefined : JSON.parse(readFileSync(given(live), "utf8")),
});
let said = [hash(parts), ...hashes(parts)];
if (!hashOnly) {
  const project = join(given(first), "project");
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
