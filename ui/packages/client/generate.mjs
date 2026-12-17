// SPDX-License-Identifier: Apache-2.0
// Writes the package's types from the schemas of `contracts/`.
//
// Run from anywhere in the repository:
//
// - `pnpm --dir ui --filter @kinegraph/client run generate` writes each file that is stale, and prints `wrote <path>`;
// - with `--check` it writes nothing, prints `stale <path>` with the command that mends it, and exits 1.
import { readFile, writeFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

import { compileFromFile } from "json-schema-to-typescript";

const COMMAND = "pnpm --dir ui --filter @kinegraph/client run generate";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../../", import.meta.url);

/** Each generated file, and the schema that it is written from. */
const FILES = [
  {
    path: "ui/packages/client/src/describe.ts",
    schema: "contracts/schemas/describe.v1.json",
  },
];

/**
 * Returns the types that a schema states, as its generated file holds them.
 *
 * @param {string} schema
 */
export async function written(schema) {
  return compileFromFile(fileURLToPath(new URL(schema, ROOT)), {
    // A field that the schema does not name is the reader's to pass over, and is no part of the type.
    additionalProperties: false,
    bannerComment: `// SPDX-License-Identifier: Apache-2.0
// Written from \`${schema}\`, and never by hand, by:
//     ${COMMAND}`,
  });
}

/**
 * Returns whether the committed text, or none where the file does not exist, is not what its schema says now.
 *
 * @param {string | undefined} committed
 * @param {string} text
 */
export function stale(committed, text) {
  return committed !== text;
}

/**
 * Returns the text of a file, or none where it does not exist.
 *
 * @param {URL} place
 */
async function committed(place) {
  try {
    return await readFile(place, "utf8");
  } catch (error) {
    if (error instanceof Error && "code" in error && error.code === "ENOENT") {
      return undefined;
    }
    throw error;
  }
}

if (import.meta.main) {
  const words = process.argv.slice(2);
  const check = words.length === 1 && words[0] === "--check";
  if (!check && words.length > 0) {
    throw new Error("give nothing, which writes the files, or `--check`");
  }
  for (const { path, schema } of FILES) {
    const place = new URL(path, ROOT);
    const text = await written(schema);
    if (!stale(await committed(place), text)) {
      continue;
    }
    if (check) {
      process.exitCode = 1;
      console.log(`stale ${path}: run \`${COMMAND}\`, and commit what it writes`);
    } else {
      await writeFile(place, text);
      console.log(`wrote ${path}`);
    }
  }
}
