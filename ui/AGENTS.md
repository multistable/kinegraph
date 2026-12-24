`ui/` is the pnpm workspace of kinegraph's web page: `app`, the page that the program serves; `tools`, the programs that write and check the design system in `design-system/`, which the page and its boards are drawn to; `design-system`, as a package, the page's stylesheet and the list of the kit's parts; and `packages/kit`, the kit's parts in React, with their handbook. Each is held to the settings of `typescript/AGENTS.md`.

## Before you

| Before you                                                               | Open                                                         |
| ------------------------------------------------------------------------ | ------------------------------------------------------------ |
| change a colour, a face, a length, a part of the kit, a leaf or a canvas | `ui/design-system/README.md`                                 |
| draw a board, check one, or build a screen from one                      | `.agents/skills/drawing-screens/SKILL.md`                    |
| change a part of the kit in React, or the handbook                       | `ui/design-system/README.md`, then the part's leaf           |
| change the page                                                          | `typescript/AGENTS.md`, then `[member.ui]` of `members.toml` |
| change what writes or checks the design system                           | `ui/tools/src/files.ts`                                      |

## Rules

- **`ui/design-system/foundations/tokens.json` is the one source of the design tokens,** written in the Design System artifact's own shape. A table that its schema, `ui/tools/src/schema.ts`, refuses is refused, and the schema admits only what the artifact keeps and the canvas's stylesheet can write, and no curve whose own numbers a browser refuses: a curve's first and third numbers are from 0 to 1; the checks between fields, in `ui/tools/src/table.ts`, refuse the rest. Held by the check `design-system`; the test "a field that the schema refuses is said once, at its path" in `ui/tools/tests/schema.test.ts`; the test "a table whose fields disagree is refused, once for each disagreement" in `ui/tools/tests/table.test.ts`.
- **What `pnpm --dir ui run gen` writes is never edited:** `canvas/kit/`, `page/`, `foundations/tokens.md`, `components/parts.md` and `design-rules.md` of `ui/design-system/`. Held by the check `design-system`.
- **The page's stylesheet, `page/kinegraph.css`, is the canvas's but for its head and the faces' sources,** which are the files of `fonts/`. Held by the test "the page's sheet is the canvas's, but for the faces' sources" in `ui/tools/tests/files.test.ts`.
- **A part of the kit in React draws the markup that the signed-off boards draw for it, and takes the kit's own looks,** never a type of the client library: which look a status or a phase takes is a screen's to say. Its markup: held by its tests in `ui/packages/kit/tests/`; the rest, a reader.
- **The handbook shows every part of the kit, in both themes;** a heading of `page/parts.json` that it does not show yet stands in its list of what is owed. Held by the test "the handbook shows every part of the kit, but the headings owed" in `ui/packages/kit/tests/handbook/handbook.test.tsx`.
- **The canvas's stylesheet, `canvas/kit/kinegraph.css`, is the one signed off, byte for byte:** it is written from four sources, `tokens.json`, `components/kit.css`, the faces in `fonts/` and their licences, and `kit.css` is copied into it as it stands, so it is laid out by hand and Prettier leaves it. Held by the test "the generated sheet is the signed-off one, byte for byte" in `ui/tools/tests/files.test.ts`.
- **A design rule is written once, in its leaf, under an ID of its own, with its reason and what holds it,** and `design-rules.md`, written from the leaves, is its index. Held by the test "every leaf is whole" in `ui/tools/tests/files.test.ts`; the check `design-system` keeps the index current, naming `ui/design-system/design-rules.md` stale until it is written again from the leaves; that it is written once, a reader.
- **A canvas under `ui/design-system/canvases/` is kept as its sign-off record says, which stands beside it and holds what was signed off and what was changed since on the maintainer's word,** and no screen is built before its canvas is signed off. Held by a reader.
- **Change this file in the change that adds a package to the workspace, or a word to its language.**

## Map

- `ui/app/`: the page, built into `ui/bundle/`.
- `ui/packages/kit/`: the kit's parts in React, by area in `src/<area>/`, given through its `exports`; the handbook, `handbook.html` and `src/handbook/`; their tests in `tests/`. It reads the design system through that package's `exports`, `ui/design-system/package.json`.
- `ui/tools/generate.ts`: writes the design system's generated files, `ui/tools/boards.ts` checks the boards, and `ui/tools/artifact.ts` builds the files of the Design System artifact; their modules are in `ui/tools/src/`, their tests in `ui/tools/tests/`, and what the tests share in `ui/tools/tests/helpers/`.
- [`ui/design-system/`](design-system/README.md): the design tokens, the leaves, the kit and the canvases.

## Language

Owns:

- **design token**: a named value of `tokens.json`, such as a colour, a length or a duration.
- **design rule**: a norm of the design system, `DS-<AREA>-NNN`, written in its leaf.
- **lint**: a rule of ast-grep, a file of `tools/xtask/rules/`, named as a design rule's holder: the lint `<word>`. What the check `boards` runs has no name of its own.
- **leaf**: a Markdown file of the design system that opens with the code that it covers.
- **kit**: the parts that the page and the boards are drawn with: the classes `k-` of `components/kit.css`, with the states and the pieces that they take, which are the sheet's other classes; in React, the components of `ui/packages/kit/`.
- **look**, of a state: how the kit draws it, the shape of its mark, its tone and its word. A screen gives each status, phase or open kind its look.
- **handbook**: the page that shows every part of the kit, in each of its states, in both themes. Vite serves it on request, and nothing builds it or ships it.
- **canvas**: a Design canvas project, `canvas.json` and its boards, under `ui/design-system/canvases/<name>/`.
- **board**: one page of a canvas, a `.dc.html` file.
- **scaffold**: the classes that every board draws itself in: its sheet, heads, rows, notes and post-its, which `ui/tools/src/boards.ts` lists. No screen takes them.
- **post-it**: a note on a board, an element of class `postit`, headed by its first child element. One headed "Addition to the system" names each addition by its class.
- **addition**, to the system: what a board draws that the kit does not hold, as a class of its own `<style>` past the scaffold or in an element's own `style`. A post-it names it by its class's whole name, which no letter, digit, `-` or `_` touches, and the canvas's sign-off decides whether it joins the kit.
- **stylesheet**, or **sheet**: a CSS file, such as `kinegraph.css`, which a board links.
- **sign-off**: the maintainer's yes to a canvas. Its **sign-off record** stands beside the canvas, with the date and the maintainer's words.
- **sample titles**: the titles of refusals that a board shows. The server serves the real ones.
- **cover**, of the Design System artifact: `components/Cover/preview.html`, the card that the artifact's page shows above the system.
- **hash**, of the artifact: the first 16 hex digits of a SHA-256 over the path and the body of each file that it shows, all but `sync.json` and its index; `sync.json` holds the hash of its build.
- **index**: of the design rules, `design-rules.md`; of the artifact, its `project/design-system.json`, which its page reads.
- **live**, of the artifact's index: the one that its page holds now, whose own fields a build keeps.

Never says:

- **token** alone, for a design token: the runs' token is what moves on an edge.
- **rule** alone, for a design rule, where `tools/AGENTS.md`'s rule could be read.
- **approval**, of a canvas: it is a sign-off. An approval is the runs' word, which the screens show.
- **stand-in** or **placeholder**, for the sample titles.

Uses **check** and **rule** as `tools/AGENTS.md` gives them.

## Commands

Put `target/tools/bin` first on your `PATH`, so that `node` and `pnpm` are the pinned ones.

```sh
cargo xtask verify --member ui  # every check of the member
pnpm --dir ui install --frozen-lockfile  # once, and when the lock file changes
pnpm --dir ui run gen  # writes the design system's generated files again
pnpm --dir ui run gen --check  # names each stale file, a table, its contrast pairs, a kit or a folder of leaves that does not exist, each field the schema refuses, once it takes the table each disagreement between fields, once none remains each file it names that is missing, then each contrast pair it refuses, then a kit it cannot read, at its line; writes nothing
pnpm --dir ui run boards  # what the check `boards` runs, over every board of every canvas
pnpm --dir ui run artifact --hash  # the hash of what the Design System artifact shows, and of each file
pnpm --dir ui run handbook  # serves the handbook, at /handbook.html of the address it prints
pnpm --dir ui/tools run test tests/files.test.ts  # one file's tests
pnpm --dir ui/packages/kit run test tests/state/mark.test.tsx  # one file's tests of the kit
```
