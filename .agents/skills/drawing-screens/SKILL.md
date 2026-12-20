---
name: drawing-screens
description: "How a screen of kinegraph's web page is drawn before it is built: a board on the design system, on a Design canvas on claude.ai or in a canvas in git; the check `boards`; the hand-over and the sign-off; building a screen from a signed-off board; and building the Design System artifact again. Use before you draw a board, change a canvas, build a screen, or change what the artifact carries, and when `cargo xtask verify` prints `boards`."
---

# Drawing screens

This skill states no design rule: a step that rests on one names the page that holds it. [`ui/AGENTS.md`](../../../ui/AGENTS.md) holds the words (design token, design rule, leaf, kit, canvas, board, scaffold, post-it, addition, sign-off, and the artifact's cover, hash and index), [`ui/design-system/README.md`](../../../ui/design-system/README.md) says which leaf to read for a change, and the leaf [`ui/design-system/canvases/drawing.md`](../../../ui/design-system/canvases/drawing.md) holds how a board is drawn, DS-BOARD-001 to 006.

## Draw a board

1. Read the drawing leaf, then the leaves of what the board shows: the README's table names them.
2. Choose where to draw:
   - **On claude.ai:** make a Design canvas that picks the design system `kinegraph` by its title. The canvas installs the system's files at `ds/kinegraph/`; the system's readme is the drawing leaf, and each other leaf stands at its path, the kit's at `components/Kit/README.md`.
   - **In git:** a folder `ui/design-system/canvases/<name>/` with `canvas.json`, its boards, and `ds/kinegraph/kinegraph.css`, a copy of `ui/design-system/canvas/kit/kinegraph.css`. `canvases/system/` is the example.
3. Draw each board in the scaffold, with the kit's parts, as the boards of `canvases/system/` are drawn. What a board draws that the kit does not hold is an addition, and a post-it headed "Addition to the system" names it (DS-BOARD-004).
4. Use invented data alone (DS-BOARD-005).

## Check it

Run `pnpm --dir ui run boards` from the repository's root. It reads the boards of each canvas under `ui/design-system/canvases/`, and prints each fault with its line and its mend; `cargo xtask verify` runs it as the check `boards`. Save a canvas drawn on claude.ai into its folder first, then check it the same way.

## Hand it over

1. Name for the maintainer each addition, and each word that a board says for the first time.
2. The maintainer signs the canvas off, or asks for another round.
3. Commit the canvas as it was signed off, with its sign-off record, `sign-off.md`, beside it: the date and the maintainer's words, then what the canvas departs from, each by its design rule's ID. From then on the canvas is kept as it was signed off, as `ui/AGENTS.md` says.

## Build a screen from a signed-off board

1. No screen is built before its canvas is signed off, as `ui/AGENTS.md` says.
2. Read the board's source, its post-its among it, and not a picture of it.
3. Build with the kit's parts; those in React are the components of `ui/packages/kit/`, which the handbook shows (`pnpm --dir ui run handbook`). A screen gives each state its look. An addition joins the kit only through `ui/design-system/components/kit.css`, and the canvas's stylesheet is held to the signed-off one, byte for byte, by the test "the generated sheet is the signed-off one, byte for byte" in `ui/tools/tests/files.test.ts`: a change to the kit comes with a canvas that shows it, signed off.

## Build the artifact again

The Design System artifact on claude.ai is built from the repository, and nothing in CI publishes it. It carries the drawing leaf as its readme; each other leaf at its path, `canvases/departures.md` among them, but the kit's at `components/Kit/README.md`; the canvas's design tokens and stylesheet; the faces with their licences; and a cover, which reads no custom property but the design tokens that `tokens.css` declares. `artifactSources` in `ui/tools/src/files.ts` reads the leaves, the faces and the kit's files from the repository, and `artifact` in `ui/tools/src/artifact.ts` makes every file of the artifact from them.

1. `pnpm --dir ui run artifact --hash` prints the hash of what the artifact shows, then each file's. A published copy whose `project/sync.json` holds another hash is stale.
2. Read the live `project/design-system.json`, then run `pnpm --dir ui run artifact <folder> --index <it>` from the repository's root, from which a path given relative is read, with a folder that holds no `project/`: the files stand under `<folder>/project/`. The artifact's index keeps the fields of its page that the live index holds, and the time of the first build.
3. Whoever holds the artifact publishes the files, the index in the last call. A build deletes no file of the artifact: the same publish removes each file that the published `project/sync.json` lists and the new one does not.
