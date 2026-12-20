---
covers:
  - ui/design-system/foundations/tokens.json
---

# Space, shape and density

Holds the space scale, the radii, the lines, the one raise, the two densities and the least target.

### DS-SHAPE-001 Space, radius and line from the scale

Space comes from an 8 px unit, in steps of 4, 8, 12, 16, 24, 32, 48 and 64. Radius is 3 px on controls and modules, 6 px on panels, 2 px on a plate or a tab. Lines are 1, 1.5 and 2 px; a port that closes its node has a 4 px edge.
**Why:** few values, so a page lines up.
**Held by:** a reader, until the lint `space-scale`, over the screens' own lengths; the kit's lengths that depart from the scale as signed off stand in `ui/design-system/canvases/departures.md`.

### DS-SHAPE-002 Only buttons stand proud

A button stands 3 px proud and sinks on press. Nothing else casts a shadow.
**Why:** depth says "this can be pressed", and nothing else.
**Held by:** the lint `shadow-on-buttons-only`, over every sheet: no `box-shadow` or `text-shadow` but `none`, `initial` or one whose every shadow opens with `inset`, and no `drop-shadow()`, in a rule of which a selector does not hold the word `button`; the rest, and how far a button stands, a reader.

### DS-SHAPE-003 Two densities, and the least target

Regular: 36 px rows and 14 px text, for runs, deployments and forms. Dense: 24 px rows and 12 px mono, for firings, items, tokens, attempts and messages. Every control and row is at least 24 by 24 px.
**Why:** hundreds of items read at a glance; WCAG 2.5.8 for the targets.
**Held by:** a reader, until the accessibility test `target-size`, over every page of the handbook.
