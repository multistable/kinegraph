// SPDX-License-Identifier: Apache-2.0
// The board lint, over every board of every canvas under `ui/design-system/canvases/`.
//
// Run from the repository's root as `pnpm --dir ui run boards`. It prints each fault in the form
// that GitHub reads, `::error file=<path>,line=<n>,…,title=<design rule>::<what is wrong>`, with
// its mend after it, and exits 1 when there is one. A table of design tokens that is refused, or a
// generated sheet that is missing, is said, and it exits 1.
import { boardFaults, MENDS } from "./src/boards.ts";
import { boards, drawnWith } from "./src/files.ts";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../", import.meta.url);

/** Returns what the lint says of every board, a line for each fault. */
function said(): string[] {
  const system = drawnWith(ROOT);
  if (system === undefined) {
    return [
      "refused: the design tokens or the canvas's stylesheet cannot be read; run `pnpm --dir ui run gen`",
    ];
  }
  return boards(ROOT).flatMap(({ path, text }) =>
    boardFaults(text, system).map(
      ({ rule, line, says }) =>
        `::error file=${path},line=${line},endLine=${line},title=${rule}::${says}%0A  help: ${MENDS[rule] ?? ""}`,
    ),
  );
}

if (import.meta.main) {
  const lines = said();
  if (lines.length > 0) {
    process.exitCode = 1;
  }
  for (const line of lines) {
    // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
    console.log(line);
  }
}
