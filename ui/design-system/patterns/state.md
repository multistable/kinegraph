---
covers:
  - ui/design-system/components/kit.css
  - ui/packages/kit/src/state
---

# Run states

Holds how a run's status, a firing's phase and what a run waits for are drawn.

### DS-STATE-001 A state is a shape first

Every status, phase and open kind has a mark that differs from every other in form or fill, readable in greyscale and to protan and deutan eyes. Colour is the second channel, and the word stands beside the mark on every node, chip and row.
**Why:** WCAG 1.4.1: colour is never the only way.
**Held by:** a reader, until the screenshot test `marks-distinct-without-colour`, of the marks in greyscale and under both simulations.

### DS-STATE-002 A firing's state is its phase, and what its run waits for

The mark shows the phase. Where a running firing has an entry in its run's `open`, the entry's `open` is the second word: running · approval, running · held firing, running · timer. Where a person is needed (an approval, a held firing), the mark is the amber diamond and the node is filled amber.
**Why:** the record states a firing's phase and its run's open apart (record §2.2, §2.6); one word for both would be the screen's own.
**Held by:** a reader, until the unit test `state-words-exhaustive`, over every word of both sets that the build writes.
