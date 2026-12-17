// SPDX-License-Identifier: Apache-2.0
// Writes the package's types from the schemas of `contracts/`.
//
// Run from the repository's root:
//
// - `pnpm --dir typescript/kinegraph run generate` writes each file that is stale, and prints `wrote <path>`;
// - with `--check` it writes nothing, prints `stale <path>` with the command that mends it, and exits 1.
import { existsSync } from "node:fs";
import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { compileFromFile } from "json-schema-to-typescript";

const COMMAND = "pnpm --dir typescript/kinegraph run generate";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../", import.meta.url);

/** Each generated file, and the schema that it is written from. */
const FILES = [
  {
    path: "typescript/kinegraph/src/describe.ts",
    schema: "contracts/schemas/describe.v1.json",
  },
];

/** Returns the types that a schema states, as its generated file holds them. */
export function written(schema: string): Promise<string> {
  return compileFromFile(fileURLToPath(new URL(schema, ROOT)), {
    // A field that the schema does not name is the reader's to pass over, and is no part of the type.
    additionalProperties: false,
    bannerComment: `// SPDX-License-Identifier: Apache-2.0
// Written from \`${schema}\`, and never by hand, by:
//     ${COMMAND}`,
  });
}

/** Returns whether the committed text, or none where the file does not exist, is not what its schema says now. */
export function stale(committed: string | undefined, text: string): boolean {
  return committed !== text;
}

/** Writes a file where it is stale, or with `check` only finds that it is. Returns the line that says so, or none. */
async function renew(check: boolean, path: string, schema: string): Promise<string[]> {
  const place = new URL(path, ROOT);
  const committed = existsSync(place) ? await readFile(place, "utf8") : undefined;
  const text = await written(schema);
  if (!stale(committed, text)) {
    return [];
  }
  if (check) {
    process.exitCode = 1;
    return [`stale ${path}: run \`${COMMAND}\`, and commit what it writes`];
  }
  await writeFile(place, text);
  return [`wrote ${path}`];
}

if (import.meta.main) {
  const words = process.argv.slice(2);
  const check = words.length === 1 && words[0] === "--check";
  if (!check && words.length > 0) {
    throw new Error("give nothing, which writes the files, or `--check`");
  }
  const said = await Promise.all(FILES.map(({ path, schema }) => renew(check, path, schema)));
  for (const line of said.flat()) {
    // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
    console.log(line);
  }
}
