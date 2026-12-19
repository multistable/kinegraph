---
name: drawing-screens
description: "How a screen of kinegraph's web page is drawn before it is built: a board on the design system, as a Design canvas on claude.ai or as a canvas in git; the board lint; the hand-over and the sign-off; building a screen from a signed-off board; and building the Design System artifact again. Use before you draw a board, change a canvas, build a screen, or change what the artifact shows, and when `cargo xtask verify` prints `boards`."
---

# Drawing screens

This skill states no design rule: each step names the page that holds it. [`ui/AGENTS.md`](../../../ui/AGENTS.md) holds the words (design token, design rule, kit, canvas, board, sign-off), [`ui/design-system/README.md`](../../../ui/design-system/README.md) says which leaf to read for a change, and the leaf [`ui/design-system/canvases/drawing.md`](../../../ui/design-system/canvases/drawing.md) holds how a board is drawn, DS-BOARD-001 to 006.

## Draw a board

1. Read the drawing leaf, then the leaves of what the board shows: the README's table names them.
2. Choose where to draw:
   - **On claude.ai:** make a Design canvas that picks the design system `kinegraph` by its title. The canvas installs the system at `ds/kinegraph/`, and the system's readme and sections are the leaves.
   - **In git:** a folder `ui/design-system/canvases/<name>/` with `canvas.json`, a board `<Snn-Name>.dc.html` for each sheet, and `ds/kinegraph/kinegraph.css`, a copy of `ui/design-system/canvas/kit/kinegraph.css`. `canvases/system/` is the example.
3. Draw each board in the frame that `ui/tools/src/boards.ts` lists, with the kit's parts, the classes `k-`, under a root `<div class="k-board" data-theme="light">`, or `"dark"`. A part that the kit does not hold is an addition: a class of the board's own, with a post-it headed "Addition to the system".
4. Use invented data alone (DS-BOARD-005).

## Lint it

Run `pnpm --dir ui run boards` from the repository's root. It reads every board of every canvas under `ui/design-system/canvases/`, and prints each fault with its line and its mend; `cargo xtask verify` runs it as the check `boards`. A canvas drawn on claude.ai is saved into its folder first, then linted the same way.

## Hand it over

1. Name for the maintainer each addition, and each word that a board says for the first time.
2. The maintainer signs the canvas off, or asks for another round.
3. Commit the canvas as it was signed off, with its sign-off record, `sign-off.md`, beside it: the date and the maintainer's words, then what the canvas departs from, each by its design rule's ID. From then on its files are kept byte for byte.

## Build a screen from a signed-off board

1. No screen is built before its canvas is signed off, as `ui/AGENTS.md` says.
2. Read the board's source, its post-its among it, and not a picture of it.
3. Build with the kit's parts. An addition joins the kit only through `ui/design-system/components/kit.css`, and the canvas's stylesheet is held to the signed-off one, byte for byte: a change to the kit comes with a canvas that shows it, signed off.

## Build the artifact again

The Design System artifact on claude.ai is built from the repository, and nothing in CI publishes it.

1. `pnpm --dir ui run artifact --hash` prints the hash of what the artifact shows, then each file's. A published copy whose `project/sync.json` holds another hash is stale.
2. Read the live `project/design-system.json`, then run `pnpm --dir ui run artifact <folder> --index <it>`: the files stand under `<folder>/project/`, the cover after what it shows and the index last. The index keeps the page's own fields and the time of the first build.
3. Whoever holds the artifact publishes the files, the index in the last call. A build never deletes a file of the artifact.
