---
covers:
  - ui/tools/src/boards.ts
  - ui/tools/src/values.ts
  - ui/tools/boards.ts
---

# Drawing a board

Holds how a board of a canvas is drawn: a design canvas, on claude.ai or under `ui/design-system/canvases/<name>/`, whose boards draw with the canvas's stylesheet alone. The check `boards` reads every board of every canvas here: `cargo xtask verify` runs it as `pnpm --dir ui run boards`, and CSS of a board that a parser cannot read is a finding titled `refused`, at its line.

A board draws itself in a scaffold that every board shares, whose classes (`sheet`, `head`, `note`, `postit` and the others) `ui/tools/src/boards.ts` lists. What it draws in the scaffold is the kit's parts, with invented data.

### DS-BOARD-001 A board links the canvas's stylesheet alone

A board links `ds/kinegraph/kinegraph.css` and the canvas's `./support.js`, and nothing else: no other sheet or script, no `@import`, no address on the web, and no `url()` but of a part of the board itself.
**Why:** a board shows what the system draws, and draws it the same wherever it is opened.
**Held by:** the test "a board that links anything but the canvas's stylesheet is refused" in `ui/tools/tests/boards.test.ts`, which reads every `href`, `src`, `srcset`, `poster`, `data`, `action`, `formaction` and `ping` of an element, every `@import`, and every `url()` of a `<style>`, of a `style` attribute and of SVG's attributes of colour, face and size, and takes the stylesheet as linked by a `<link>` whose `rel` holds `stylesheet`, wherever it stands; its findings are titled `board-links`; a `url()` of another SVG attribute, and the rest, a reader.

### DS-BOARD-002 No colour, face or size of a board's own

Every colour is a design token, read as `var(--…)`; every face is `var(--font-…)`; every size of type is on the type scale of `tokens.json`. A colour's value may stand on a board as text, never in a style.
**Why:** a colour or a face of a board's own is one that no screen can take.
**Held by:** the test "a colour, a face or a size of a board's own is refused" in `ui/tools/tests/values.test.ts`, which reads every declaration of a `<style>` and of a `style` attribute, and SVG's `fill`, `stroke`, `stop-color`, `flood-color`, `lighting-color`, `color`, `font-family` and `font-size`: a colour's name, a hex and a call of a colour function that `ui/tools/src/values.ts` lists, in any value of any property, a custom property's too, but `transparent` by name, which draws nothing; a size on the scale where it is written as the type scale of `tokens.json` writes it, such as `12px`; and, by the test "a face or a size from a design token that the board declares again, or none declares, is refused" in `ui/tools/tests/values.test.ts`, a face or a size by a design token that the board declares again as the board's own. Its findings are titled `board-colour`, `board-face` and `board-size`; a system colour, and the rest, a reader.

### DS-BOARD-003 Every design token it reads is the stylesheet's

Every `var(--…)` that a board reads is declared by `kinegraph.css`, or by the board itself.
**Why:** a design token that the stylesheet does not declare draws nothing, and the board looks whole when it is not.
**Held by:** the test "a design token that the stylesheet does not declare is refused" in `ui/tools/tests/values.test.ts`, which reads every `var()` of the board's styles and of SVG's attributes of colour, face and size; its findings are titled `board-token`; the rest, a reader.

### DS-BOARD-004 An addition carries its post-it

A class that the board's own `<style>` defines, past the scaffold and the kit, is an addition to the system. A post-it headed "Addition to the system" names it and says what it is for, so that the canvas's sign-off decides whether it joins the kit. What a board draws from design tokens in an element's own `style` is an addition too, with its post-it.
**Why:** a board that adds to the system says so, or the addition is built as if the kit held it.
**Held by:** the test "an addition that no post-it names is refused" in `ui/tools/tests/boards.test.ts`, which reads each class of the board's own `<style>` past the scaffold and the kit, and the text of each post-it after its heading; its findings are titled `board-addition`; an addition drawn in an element's own `style`, and the rest, a reader.

### DS-BOARD-005 Invented data alone

A board's names, ids, times and figures are invented: never a person's, a company's or a real run's.
**Why:** a board is public, and is read as a picture of the product.
**Held by:** a reader.

### DS-BOARD-006 Every part it names is the kit's

Every class `k-` that a board names is a part that `kinegraph.css` defines. A part that the kit does not hold is drawn as an addition, with a class of the board's own.
**Why:** a part that the kit does not define draws as nothing, and the board looks whole when it is not.
**Held by:** the test "a part that the kit does not define is refused" in `ui/tools/tests/boards.test.ts`, which reads every class `k-` of a `class` attribute and of the board's own `<style>`; its findings are titled `board-part`; the rest, a reader. Its one departure, on six signed-off boards, stands in `ui/design-system/canvases/departures.md`.
