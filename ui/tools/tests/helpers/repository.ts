// SPDX-License-Identifier: Apache-2.0
// The repository, and a small repository of a test's own, removed when the test's file ends: the
// files given, and, where a test runs one, a program of `ui/tools/` with its code.
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { afterAll } from "vitest";

/** The repository's root, from which every path here is named. */
export const ROOT = new URL("../../../../", import.meta.url);

/** The table of design tokens, by its path from the root. */
export const TABLE = "ui/design-system/foundations/tokens.json";

/** The tools of the repository, whose programs and code a small repository takes. */
const TOOLS = fileURLToPath(new URL("../../", import.meta.url));

const made: string[] = [];

afterAll(() => {
  for (const root of made) {
    rmSync(root, { recursive: true, force: true });
  }
});

/** Returns the root of a small repository that holds the files given, and nothing else. */
export function holding(files: Readonly<Record<string, string>>): string {
  const root = mkdtempSync(join(tmpdir(), "kinegraph-"));
  made.push(root);
  for (const [path, text] of Object.entries(files)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

/** Returns a small repository's root as the code of `ui/tools/` takes one. */
export function rooted(root: string): URL {
  return pathToFileURL(`${root}/`);
}

/** Gives a small repository a program of `ui/tools/`, its code, and the packages that they read. */
export function taking(root: string, program: string): void {
  mkdirSync(join(root, "ui/tools"), { recursive: true });
  cpSync(join(TOOLS, program), join(root, "ui/tools", program));
  cpSync(join(TOOLS, "src"), join(root, "ui/tools/src"), { recursive: true });
  symlinkSync(join(TOOLS, "node_modules"), join(root, "ui/tools/node_modules"));
}

/**
 * Runs a program of a small repository with the words given, in `ui/tools/`, where pnpm runs the
 * tools' programs: how it exits, its lines, and what it says on its error stream.
 */
export function run(
  root: string,
  program: string,
  ...words: string[]
): [number | null, string[], string] {
  const ran = spawnSync(process.execPath, [join(root, "ui/tools", program), ...words], {
    cwd: join(root, "ui/tools"),
    encoding: "utf8",
  });
  return [ran.status, ran.stdout.split("\n").filter((line) => line !== ""), ran.stderr];
}
