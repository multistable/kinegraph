---
covers:
  - ui/design-system/components/kit.css
---

# Components

Holds the kit's parts that carry a design rule: the guarded stop, an act that is off, a refusal, readouts, and the dial. Every part is a `k-` class of `kinegraph.css`, drawn on the board `S10-Components`, titled "sheet 10".

### DS-KIT-001 Stop is guarded

Stop takes two moves: lift the guard (a press, Enter or Space), then press Stop, which takes the focus as the guard lifts. Esc lowers the guard. Stop has no shortcut of one key.
**Why:** stopping a run cannot be undone.
**Held by:** a reader, until the end-to-end test `guarded-stop`.

### DS-KIT-002 An act the role does not hold is off, and says why

It stays in its place, off, with its reason beneath it: "Your role, viewer, does not hold start."
**Why:** a hidden act is a question; a reason is an answer (principals §3).
**Held by:** a reader, until the unit test `off-says-why`, over the permissions table.

### DS-KIT-003 A refusal is shown as the server wrote it

A problem shows its `title`, its `reason`, class and status in mono, its `fix` as the next move, and its `details` beneath. The screen adds no words of its own. A refusal of class `transient` or `generic` is drawn as a failure; any other is not.
**Why:** one wording, owned by the API page (§4): a reason's two sentences are fixed, and what varies has a key.
**Held by:** a reader, until the unit test `refusal-as-written`.

### DS-KIT-004 Readouts are dark plates in both themes

A run's status, its elapsed time, its firings and what waits for a person stand in 34 px mono on a dark plate. Waits for a person lights its figures amber above 0.
**Why:** a display reads as one in light and dark.
**Held by:** the test "a readout's plate is darker than its figures, in both themes" in `ui/tools/tests/contrast.test.ts`; the test "every text pair holds 4.5 : 1 in both themes" in `ui/tools/tests/contrast.test.ts`; that a readout is drawn on the plate, a reader, until the unit test `readout-plate`.

### DS-KIT-005 The dial is decoration

The dial beside the tabs echoes the selected tab and is hidden from assistive technology; the tabs are the control.
**Why:** the instrument's charm, without a second control.
**Held by:** a reader, until the accessibility test `dial-is-decor`.
