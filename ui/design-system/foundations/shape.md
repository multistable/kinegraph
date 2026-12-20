---
covers:
  - ui/design-system/foundations/tokens.json
---

# Space, shape and density

Holds the space scale, the radii, the lines, the one raise, the two densities and the least target.

### DS-SHAPE-001 Space, radius and line from the scale

Space comes from an 8 px unit, in steps of 4, 8, 12, 16, 24, 32, 48 and 64. Radius is 3 px on controls and modules, 6 px on panels, 2 px on a plate or a tab. Lines are 1, 1.5 and 2 px; a port that closes its node has a 4 px edge.
**Why:** few values, so a page lines up.
**Held by:** a reader, until the lint `space-scale`, over the kit's and the screens' lengths.

### DS-SHAPE-002 Only buttons stand proud

A button stands 3 px proud and sinks on press. Nothing else casts a shadow.
**Why:** depth says "this can be pressed", and nothing else.
**Held by:** a reader, until the lint `shadow-on-buttons-only`: the shadow design tokens appear in the button parts alone.

### DS-SHAPE-003 Two densities, and the least target

Regular: 36 px rows and 14 px text, for runs, deployments and forms. Dense: 24 px rows and 12 px mono, for firings, items, tokens, attempts and messages. Every control and row is at least 24 by 24 px.
**Why:** hundreds of items read at a glance; WCAG 2.5.8 for the targets.
**Held by:** a reader, until the accessibility test `target-size`, over every page of the handbook.
