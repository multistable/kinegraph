// SPDX-License-Identifier: Apache-2.0
// What the check `boards` runs: every board of every canvas under `ui/design-system/canvases/`,
// read against the design rules of `ui/design-system/canvases/drawing.md`.
//
// Run from the repository's root as `pnpm --dir ui run boards`. It prints each fault in the form
// that GitHub reads, `::error file=<path>,line=<n>,…,title=<title>::<what is wrong>`, with its
// mend after it, as `ui/tools/src/findings.ts` writes it, and exits 1 when there is one. The title
// is the word of the design rule broken, or `refused` where a parser cannot read the board's CSS.
// A table of design tokens or the canvas's stylesheet that does not exist is said so, and a table
// that is refused is said reason by reason; it then reads no board, and exits 1.
import { boardFaults, MENDS } from "./src/boards.ts";
import { boards, drawnWith } from "./src/files.ts";
import { finding } from "./src/findings.ts";

/** The repository's root, from which every path here is named. */
const ROOT = new URL("../../", import.meta.url);

const drawn = drawnWith(ROOT);
const said =
  drawn.kind === "refused"
    ? drawn.faults.map((fault) => `refused: ${fault}`)
    : boards(ROOT).flatMap(({ path, text }) =>
        boardFaults(path, text, drawn.system).map(({ title, line, says }) =>
          finding(path, title, says, MENDS[title], line),
        ),
      );
if (said.length > 0) {
  process.exitCode = 1;
}
for (const line of said) {
  // oxlint-disable-next-line eslint/no-console -- this is a program, and the line is what it says
  console.log(line);
}
