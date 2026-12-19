---
covers:
  - ui/design-system/components/kit.css
---

# Keyboard and focus

Holds the focus ring, and every act by keyboard.

### DS-KEYS-001 Focus is an ink ring

Focus is a 3 px ring in `ring` at a 2 px offset, in both themes; never amber alone.
**Why:** WCAG 2.4.7, and 3 : 1 against every surface it meets.
**Held by:** the test "every mark that a person needs holds 3 : 1 in both themes" in `ui/tools/tests/contrast.test.ts`; that every control shows it, a reader, until the accessibility test `focus-ring`, of every control in both themes.

### DS-KEYS-002 Everything by keyboard

Every act is reachable by keyboard. ? lists the shortcuts. j and k move between rows, Enter opens, Esc closes, / finds, g then r goes to runs; in the graph the arrow keys move along edges and t moves to the firings table. No act that cannot be undone has a key of its own.
**Why:** the people who run workflows work at a keyboard, and WCAG 2.1.1 asks it of every act.
**Held by:** a reader, until the end-to-end test `keyboard-map`.
