// SPDX-License-Identifier: Apache-2.0
// What the check `boards` runs: every board of every canvas under `ui/design-system/canvases/`,
// read against the design rules of `ui/design-system/canvases/drawing.md`.
//
// Run from the repository's root as `pnpm --dir ui run boards`. It prints each fault in the form
// that GitHub reads, `::error file=<path>,line=<n>,…,title=<design rule>::<what is wrong>`, with
// its mend after it, and exits 1 when there is one. A table of design tokens or the canvas's
// stylesheet that does not exist is said so, and a table that is refused is said reason by reason;
// it then reads no board, and exits 1.
import { boardFaults, MENDS } from "./src/boards.ts";
import { boards, drawnWith } from "./src/files.ts";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../", import.meta.url);

const drawn = drawnWith(ROOT);
const said =
  drawn.kind === "refused"
    ? drawn.faults.map((fault) => `refused: ${fault}`)
    : boards(ROOT).flatMap(({ path, text }) =>
        boardFaults(text, drawn.system).map(
          ({ rule, line, says }) =>
            `::error file=${path},line=${line},endLine=${line},title=${rule}::${says}%0A  help: ${MENDS[rule] ?? ""}`,
        ),
      );
if (said.length > 0) {
  process.exitCode = 1;
}
for (const line of said) {
  // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
  console.log(line);
}
