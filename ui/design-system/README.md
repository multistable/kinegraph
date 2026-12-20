# The design system

What kinegraph's web page is drawn to: one table of design tokens, the leaves, where the design rules are written, the kit that the page and the boards are drawn with, and the canvases that were signed off. [`ui/AGENTS.md`](../AGENTS.md) holds its words.

## You are changing X: read Y

| You are changing                                                       | Read                                                                                                    |
| ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------- |
| a colour, or a pair that must stay legible                             | [`foundations/colour.md`](foundations/colour.md), then [`foundations/tokens.md`](foundations/tokens.md) |
| a face, a size of type, or how an id, a value or an instant is written | [`foundations/type.md`](foundations/type.md)                                                            |
| a space, a radius, a line, a shadow, a density or a target             | [`foundations/shape.md`](foundations/shape.md)                                                          |
| a duration, or what moves                                              | [`foundations/motion.md`](foundations/motion.md)                                                        |
| a part of the kit                                                      | [`components/kit.md`](components/kit.md), then [`components/parts.md`](components/parts.md)             |
| a part of the kit in React, or the handbook                            | the part's leaf, then [`ui/packages/kit/`](../packages/kit/)                                            |
| how a graph is drawn                                                   | [`patterns/graph.md`](patterns/graph.md)                                                                |
| how a run's or a firing's state is drawn                               | [`patterns/state.md`](patterns/state.md)                                                                |
| a place that is empty, being read, or out of reach                     | [`patterns/conditions.md`](patterns/conditions.md)                                                      |
| the focus ring, or an act by keyboard                                  | [`patterns/keys.md`](patterns/keys.md)                                                                  |
| a word that a screen says                                              | [`words/words.md`](words/words.md)                                                                      |
| a canvas, or a board of one                                            | [`canvases/drawing.md`](canvases/drawing.md), then the canvas's sign-off record                         |
| a design rule, or what holds one                                       | [`design-rules.md`](design-rules.md), then its leaf                                                     |

## Folders

- `foundations/`: `tokens.json`, the one source of the design tokens, in the Design System artifact's own shape; `contrast.json`, the pairs whose contrast is held; the leaves of colour, type, shape and motion; and `tokens.md`, written from the first two.
- `fonts/`: the three open faces, each file as published, with its licence.
- `components/`: `kit.css`, the kit's parts; their leaf; and `parts.md`, written from `kit.css` and `tokens.json`.
- `patterns/`: the leaves of the graph, the states, the conditions and the keys.
- `words/`: the leaf of what a screen says.
- `page/`: the page's stylesheet, `kinegraph.css`, the canvas's but with the faces by their files of `fonts/`, and `parts.json`, the kit's classes by heading, as `components/parts.md` shows them; `pnpm --dir ui run gen` writes both, and `package.json` gives them to the page's packages, as `./page.css` and `./parts.json`.
- `canvas/kit/`: the canvas's design tokens and stylesheet, which `pnpm --dir ui run gen` writes. `kinegraph.css` is written from four sources, `tokens.json`, `components/kit.css`, the faces in `fonts/` and their licences; it is the one stylesheet that a board links, and stands alone: the design tokens for each theme, the fonts inline with their licences, the type styles and the kit. `tokens.css` and `tokens.json` are the design tokens alone.
- `canvases/`: `drawing.md`, the leaf of how a board is drawn; `departures.md`, the leaf of where the signed-off canvas departs from the design rules; and in `canvases/<name>/`, a canvas as it was signed off, whose boards link `ds/kinegraph/kinegraph.css` alone, and its sign-off record.
- `design-rules.md`: every design rule by its ID, written from the leaves.

The Design System artifact on claude.ai is built from this folder, as the skill `drawing-screens` says: its readme is `canvases/drawing.md`, each other leaf stands at its path, `canvases/departures.md` among them, but the kit's at `components/Kit/README.md`, and it carries the canvas's design tokens and stylesheet and the faces with their licences.

## How a change is made

1. Change a source: `tokens.json`, `contrast.json`, `kit.css` or a leaf.
2. Run `pnpm --dir ui run gen`, and commit what it writes.
3. Run `cargo xtask verify --member ui`. Its check `design-system` names a generated file that is stale, and each reason that nothing is written, at the file that holds it; its check `boards`, each fault of a board; its rules of ast-grep, a stylesheet's fault; and the tests of `ui/tools/` hold the contrast, reduced motion, the fonts, the signed-off stylesheet, the signal, the leaves, and every ID that a Markdown, HTML, CSS or JSON file under `ui/design-system/` names. The design system has no check of links of its own: its Markdown files are read by the check `guides`, as every Markdown file of the repository is.

A leaf opens with a line `---`, then `covers:` and a line `  - <path>` for each path of the code that it covers, or `covers: []`, then a line `---`. Each design rule is `### DS-<AREA>-NNN <title>`, the design rule, a `**Why:**` line and a `**Held by:**` line, which names a test as `the test "<title>" in` and its file, a rule of ast-grep as ``the lint `<word>` ``, or says "a reader"; every `###` heading of a leaf is a design rule's. A design rule's heading and its `**Held by:**` line hold no `](`: the index copies both as they are written, and a link written so would lead elsewhere from there. A leaf holds 80 lines.
