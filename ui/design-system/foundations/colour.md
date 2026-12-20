---
covers:
  - ui/design-system/foundations/tokens.json
  - ui/design-system/foundations/contrast.json
---

# Colour

Holds the three layers of design tokens, what each hue means, and the contrast that every pair holds in light and dark.

Colours come in three layers in `tokens.json`, by alias: a raw value (`amber-500`), a meaning that names one raw value per theme (`signal` is `{amber-500}`), and a component design token that names a meaning (`lamp-person` is `{signal}`). A part uses component and meaning design tokens, never a raw one.

### DS-COLOUR-001 Amber means a person is needed

Amber fills only what waits for a person (an open approval, a held firing), the count of them, and the answer that moves it on: Approve, Run again. Reject is a quiet button, Fail a red one, and every other primary act an ink one.
**Why:** one signal colour stays a signal only while nothing else uses it.
**Held by:** the test "the signal fills the kit's parts for a person alone" in `ui/tools/tests/signal.test.ts`, over every design token that resolves to the signal, as a `var()` of `kit.css` reads it, each selector of a list judged alone, a part for a person known by its selector's words; a selector that names a person's part to leave it out, as `:not(.k-button--person)` does, the signal on a board or the page, and which act moves a person's wait on, a reader.

### DS-COLOUR-002 Only the abnormal is lit

Succeeded and completed are ink, never green. Running is blue, failure red, a person needed amber; the rest is muted.
**Why:** a run page is mostly settled work; colour is spent on what needs an eye.
**Held by:** a reader, until the unit test `state-tone-table`, over the tone of every status, phase, open kind, verdict and receipt.

### DS-COLOUR-003 Text holds 4.5 : 1, light and dark

Every text pair holds 4.5 : 1 or more in both themes, large text too: the 3 : 1 allowance for large text is not used.
**Why:** WCAG 1.4.3, with one bar to remember.
**Held by:** the test "every text pair holds 4.5 : 1 in both themes" in `ui/tools/tests/contrast.test.ts`.

### DS-COLOUR-004 Marks a person needs hold 3 : 1

`frame` draws what a person must see to read a state or find a control: a node at rest, a field's edge, a hollow lamp, an edge not settled. It holds 3 : 1 on ground and on surface in both themes. `rule` draws dividers that carry nothing alone.
**Why:** WCAG 1.4.11.
**Held by:** the test "every mark that a person needs holds 3 : 1 in both themes" in `ui/tools/tests/contrast.test.ts`.

### DS-COLOUR-005 Every amber fill has a dark edge

An amber fill is always edged in 2 px of `on-signal`, which is dark in both themes.
**Why:** amber is 1.67 : 1 on the light ground; its dark edge, 14.84 : 1, carries the mark (WCAG 1.4.11).
**Held by:** a reader, until the screenshot test `amber-has-an-edge`, of every part that fills amber, in both themes.

### DS-COLOUR-006 Dark is the same system

Every meaning and component design token has a dark value that passes the same bars. The page follows the system's setting until a person chooses a theme.
**Why:** light and dark cannot drift apart when both are values of one design token.
**Held by:** the test "every text pair holds 4.5 : 1 in both themes" in `ui/tools/tests/contrast.test.ts`; the test "every mark that a person needs holds 3 : 1 in both themes" in `ui/tools/tests/contrast.test.ts`, which hold each pair that `contrast.json` lists, in both themes; that a colour drawn as text, or under text, has its pair listed there, and that the page follows the system's setting, a reader.
