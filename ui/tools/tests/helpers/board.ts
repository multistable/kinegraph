// SPDX-License-Identifier: Apache-2.0
// A small board, as a canvas writes one, and its faults as the check `boards` finds them against
// the system that the repository holds, for the tests of the check.
import { boardFaults, type System } from "../../src/boards.ts";
import { type Drawn, drawnWith } from "../../src/files.ts";
import { ROOT } from "./repository.ts";

/** A board of a canvas of its own, which no departure of the signed-off canvas names. */
export const SMALL = "ui/design-system/canvases/small/a.dc.html";

/** The system as the repository holds it: the canvas's stylesheet, and the type scale. */
export const SYSTEM = systemOf(drawnWith(ROOT));

/** Returns the system drawn, or throws, saying why it cannot be read. */
function systemOf(drawn: Drawn): System {
  if (drawn.kind === "refused") {
    throw new Error(`the system cannot be read: ${drawn.faults.join("; ")}`);
  }
  return drawn.system;
}

/** Returns a board as a canvas writes one: its links, its own styles on line 7, then its body. */
export function board(
  styles: string,
  body: string,
  links = '<link rel="stylesheet" href="ds/kinegraph/kinegraph.css">',
): string {
  return [
    "<!doctype html>",
    '<html lang="en">',
    "<head>",
    '<script src="./support.js"></script>',
    links,
    "<style>",
    styles,
    "</style>",
    "</head>",
    `<body>${body}</body>`,
    "</html>",
  ].join("\n");
}

/** Returns each fault of a board, at the path given or else `SMALL`, as its title and its line. */
export function where(source: string, path = SMALL): string[] {
  return boardFaults(path, source, SYSTEM).map(({ title, line }) => `${title}:${line}`);
}

/** Returns each fault of a board at `SMALL`: its title, its line and what it says. */
export function faultsOf(source: string): (string | number)[][] {
  return boardFaults(SMALL, source, SYSTEM).map(({ title, line, says }) => [title, line, says]);
}

/** Returns a fault of the title given at the line given, as many times as given. */
export function times(title: string, line: number, count: number): string[] {
  return Array.from({ length: count }, () => `${title}:${line}`);
}
