---
covers:
  - ui/design-system/foundations/tokens.json
---

# Motion

Holds what moves, for how long, what never moves, keeping up with a run's record, and reduced motion.

### DS-MOTION-001 Nothing loops

No blink, pulse, shimmer or spinner. Running is a steady lit lamp. A change of state lights in 80 ms (`motion-state`) and stops; a press travels in 60 ms, a guard or a panel opens in 120 ms.
**Why:** WCAG 2.2.2: a blink that lasts more than 5 s beside other content needs a way to pause it.
**Held by:** the lint `no-looping-animation`, over every sheet: no `@keyframes`, no `animation` but `none`, and no transition for a time written out, but zero; the rest, a reader.

### DS-MOTION-002 Keeping up can be paused

A run page keeps up with its record by asking for what changed after the number it holds: one held read of up to 60 s (API §6). Its control pauses every update, the elapsed time included, and says where it stopped: paused at record 142.
**Why:** WCAG 2.2.2 for content that updates itself, and the API's one way to keep up with a run. Live is not said of the control: a run is live until it ends, and live feed is never said.
**Held by:** a reader, until the end-to-end test `keeping-up-can-pause`.

### DS-MOTION-003 Reduced motion means no motion

While the system asks for reduced motion, every duration is `motion-reduced`, 0 ms, and a button does not travel.
**Why:** WCAG 2.3.3, kept at no cost: nothing is read from movement.
**Held by:** the test "under reduced motion, every duration is zero" in `ui/tools/tests/sheet.test.ts`.
