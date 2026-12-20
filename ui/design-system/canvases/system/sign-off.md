# Sign-off record: the system canvas

Signed off by the maintainer on 2026-12-19: "I approved, the design system looks great".

The sign-off covers the canvas as drawn: `canvas.json`, its eighteen boards (`S00-Overview` to `S13-Words` draw the system, and `S14-RunLight` to `S17-ListDark` are specimens), and the stylesheet that they link, `ds/kinegraph/kinegraph.css`. Every file is kept here byte for byte as signed off.

## The 11 departures

Eleven design rules move something that the chosen direction drew, each from what it drew to what the canvas draws. They are signed off with the canvas:

- **DS-COLOUR-001:** Send a message, Start a run and the selected tab were amber → ink.
- **DS-COLOUR-002:** the unused role ok (`#1d6a33` / `#7fd18f`) is dropped.
- **DS-COLOUR-004:** line `#8e8b81` / `#55585e` → frame `#7d7a71` (3.37 : 1) / `#72767d` (3.37 : 1 on surface).
- **DS-GRAPH-002:** the caption JOB → the kind as written, such as `shop.check_stock@2`.
- **DS-GRAPH-004:** no unsettled edge was drawn, and a failed edge was a line ending in a cross → a cross at the middle, the edge kept.
- **DS-KIT-004:** the plate was ink → a colour of its own, dark in both themes; "waits on you" → "waits for a person", the specification's words for a held step.
- **DS-MOTION-001:** the running lamp blinked at 1 Hz → steady.
- **DS-STATE-002:** the state "waiting" → the phase running, with an open approval or a held step.
- **DS-TYPE-001:** the node's kind line, 10 px → 11 px.
- **DS-TYPE-003:** the readout said RUNNING, and the run's id stood in the display face → mono, as written.
- **DS-WORDS-001:** the node's caption said JOB → the node's kind.

## The four words of the board `S13-Words`

The screen's own words, which the board `S13-Words`, titled "sheet 13", put for a decision, are signed off with the canvas:

- "waits for a person": a readout's and a list's caption.
- "keeping up", "paused", "out of reach": the control that keeps up with a record.
- "Read again", "Read now", "Read more": a list's and a page's acts.
- "Reading": a place being read.

## Older than the repository's layout

The Overview board (`S00-Overview`) says that the design rules go into `rules/<area>.md`. The board is older than the repository's layout, and is kept as signed off: the leaves stand in `foundations/`, `components/`, `patterns/`, `words/` and `canvases/`, as [`README.md`](../../README.md) maps them.

## Departures of the signed-off kit from its own design rules

DS-SHAPE-001 takes each space from the 8 px unit, in steps of 4 to 64 px, and each line from 1, 1.5 and 2 px, with 4 px for a port that closes its node. The kit as signed off writes the lengths below in pixels, of space (`padding`, `margin`, `gap`) and of line (a border's width, a stroke), rather than by a design token: each is off the scale, or on it and written raw. They are written here, and not mended: neither `kit.css` nor the design rule changes without a new sign-off. A position and a size are no space and no line of the design rule, and are not listed.

- `.k-mark .s`: `stroke-width: 2`, on the scale, and written raw.
- `.k-mark .t`: `stroke-width: 1.6`, off the scale.
- `.k-mark .f`: `stroke-width: 2`, on the scale, and written raw.
- `.k-mark .c`: `stroke-width: 2`, on the scale, and written raw.
- `.k-mark .d`: `stroke-width: 1.8`, off the scale.
- `.k-mark .b`: `stroke-width: 2.4`, off the scale.
- `.k-button`: `padding: 0 18px`, off the scale.
- `.k-input`: `padding: 0 10px`, off the scale.
- `.k-input--multi`: `padding: var(--space-8) 10px`, off the scale.
- `.k-readout-plate`: `padding: var(--space-4) 10px`, off the scale.
- `.k-table--wrap td, .k-table--wrap th[scope='row']`: `padding-top: 4px`, on the scale, and written raw.
- `.k-table--wrap td, .k-table--wrap th[scope='row']`: `padding-bottom: 4px`, on the scale, and written raw.
- `.k-dial .ring`: `stroke-width: 2`, on the scale, and written raw.
- `.k-dial .tick`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-dial .hand`: `stroke-width: 3`, off the scale.
- `.k-keep`: `padding: 0 10px`, off the scale.
- `.k-keep-pause`: `border-left: 3px solid currentColor`, off the scale.
- `.k-keep-pause`: `border-right: 3px solid currentColor`, off the scale.
- `.k-json`: `padding: var(--space-8) 10px`, off the scale.
- `.k-kbd`: `padding: 0 6px`, off the scale.
- `.k-node-face`: `gap: 2px`, off the scale.
- `.k-node-face`: `padding: 6px 9px 6px 10px`, off the scale.
- `.k-node-row`: `gap: 6px`, off the scale.
- `.k-node-items`: `gap: 2px`, off the scale.
- `.k-node-items`: `margin-top: 3px`, off the scale.
- `.k-node--open .k-node-face, .k-node--collect .k-node-face, .k-node--trigger .k-node-face, .k-node--receive .k-node-face`: `padding-left: 17px`, off the scale.
- `.k-node--trigger .k-node-face::after`: `margin-top: -9px`, off the scale.
- `.k-node--trigger .k-node-face::after`: `border-top: 9px solid transparent`, off the scale.
- `.k-node--trigger .k-node-face::after`: `border-bottom: 9px solid transparent`, off the scale.
- `.k-node--trigger .k-node-face::after`: `border-left: 9px solid var(--ink)`, off the scale.
- `.k-node--receive .k-node-face::after`: `margin-top: -10px`, off the scale.
- `.k-node--emit .k-node-face::after`: `margin-top: -9px`, off the scale.
- `.k-node--emit .k-node-face::after`: `border-top: 9px solid transparent`, off the scale.
- `.k-node--emit .k-node-face::after`: `border-bottom: 9px solid transparent`, off the scale.
- `.k-node--emit .k-node-face::after`: `border-left: 9px solid var(--ink)`, off the scale.
- `.k-node-ports`: `gap: 3px`, off the scale.
- `.k-port`: `padding: 0 5px 0 4px`, off the scale.
- `.k-node-join`: `padding: 0 5px`, off the scale.
- `.k-node-guard`: `padding: 0 4px`, on the scale, and written raw.
- `.k-node-error`: `padding: 0 5px`, off the scale.
- `.k-edge--taken`: `stroke-width: 2`, on the scale, and written raw.
- `.k-edge--not-taken`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-edge--failed`: `stroke-width: 2`, on the scale, and written raw.
- `.k-edge--unsettled`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-head--taken`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-head--not-taken`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-head--failed`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-head--unsettled`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-cross`: `stroke-width: 2.5`, off the scale.
- `.k-msg`: `stroke-width: 2`, on the scale, and written raw.
- `.k-msg-end`: `stroke-width: 2`, on the scale, and written raw.
- `.k-region`: `stroke-width: 1.5`, on the scale, and written raw.
- `.k-guard-tab`: `stroke-width: 1.5`, on the scale, and written raw.

One class departs from DS-BOARD-006: six boards (`S05-Motion`, `S06-Nodes`, `S07-Edges`, `S12-Keyboard`, `S14-RunLight` and `S15-RunDark`) name `k-node--pending`, and the kit defines it nowhere, since pending is drawn as the bare node. The check `boards` lets this one class through.
