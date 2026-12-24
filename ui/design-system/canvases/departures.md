---
covers:
  - ui/design-system/components/kit.css
  - ui/tools/src/boards.ts
---

# Where the signed-off canvas departs from the design rules

Holds places where the kit and the boards of the system canvas, as they were signed off, depart from a design rule: the kit's lengths, from DS-SHAPE-001, one class on six boards, from DS-BOARD-006, what two boards say of keeping up, from DS-MOTION-002 and DS-COND-004, and what one board says of a firing's state, from DS-STATE-002. The design rules stand, and so do the kit and the boards as signed off, until the maintainer signs off a change to them: none is mended here.

## The kit's lengths, from DS-SHAPE-001

DS-SHAPE-001 takes each space from the 8 px unit, in steps of 4 to 64 px, and each line from 1, 1.5 and 2 px, with 4 px for a port that closes its node. The kit as signed off writes the lengths below in pixels, of space (`padding`, `margin`, `gap`) and of line (a border's width, a stroke), rather than by a design token: each is off the scale, or on it and written raw. A position and a size are no space and no line of the design rule, and are not listed.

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

## A class on six boards, from DS-BOARD-006

Six boards, `S05-Motion`, `S06-Nodes`, `S07-Edges`, `S12-Keyboard`, `S14-RunLight` and `S15-RunDark`, name `k-node--pending`, and the kit defines it nowhere, since pending is drawn as the bare node. The check `boards` lets this one class through on these six boards alone.

## What two boards say of keeping up, from DS-MOTION-002 and DS-COND-004

`S01-Rules` and `S05-Motion` say that a run page keeps up with its record by one held read. Both rules name the stream of a run's updates, which the boards are older than. The canvas's sign-off record, `system/sign-off.md`, holds what each board says, under "Older than the stream".

## What one board says of a firing's state, from DS-STATE-002

`S01-Rules` says that the test `state-words-exhaustive` runs "over both closed sets". DS-STATE-002 says "over every word of both sets that the build writes", since a firing's phase and what a run waits for may gain a word (the versions page, §2). The board is older than that wording, and is kept as signed off.
