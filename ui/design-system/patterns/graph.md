---
covers:
  - ui/design-system/components/kit.css
---

# Nodes, edges and regions

Holds how a workflow's graph is drawn: nodes, ports, joins, guards, edges, message edges, regions, and the table that is its twin.

### DS-GRAPH-001 A node's silhouette says how its work goes

A node is a square-cornered module. One that settles once is plain. One that stays open (a process, a call, an approval node) has a double bar on its left. A trigger has a filled notch; a receive a hollow notch, and no in-edge. A map is stacked; a collect has a bracket on its left; a choice shows its ports as tabs; a placeholder is hatched.
**Why:** the foundations' one distinction, settles once or stays open, seen before any word is read.
**Held by:** a reader, until the screenshot test `node-silhouettes`, of every family in both themes.

### DS-GRAPH-002 A node names its kind as written

The kind line holds the kind as the document writes it (`shop.check_stock@2`), the node's id below it in mono bold, the state line last. A long kind is cut in its middle.
**Why:** the kind is what an author looks up.
**Held by:** a reader, until the unit test `node-text`.

### DS-GRAPH-003 Ports are shown where there is a choice

A node with one out-port shows none. With more, each port is a tab on its right edge, filled where active and hollow where not; a port that closes its node has a thick left edge. The `error` port sits at the bottom, drawn only where an edge leaves it.
**Why:** a port drawn is a port a reader must think about.
**Held by:** a reader, until the screenshot test `node-ports`.

### DS-GRAPH-004 Four edge states

Taken: ink, 2 px, solid, a filled head. Not taken: muted, 1.5 px, dashed. Failed: red, 2 px, a cross at its middle. Not settled yet: frame, 1.5 px, a hollow head.
**Why:** the foundations' three states (§1, law 5), and the time before one is known.
**Held by:** a reader, until the screenshot test `edge-states`.

### DS-GRAPH-005 A guard is a tab on what it guards

A guarded edge or node carries a small `when` tab; focus shows its expression.
**Why:** a skipped node beside a false guard explains itself.
**Held by:** a reader, until the screenshot test `guard-tab`.

### DS-GRAPH-006 A join is written only where it is not the default

`all_success` is not written. Any other join stands on a dark plate at the node's top left.
**Why:** the default is quiet; a deliberate choice shows.
**Held by:** a reader, until the unit test `join-plate`.

### DS-GRAPH-007 A message edge is no edge

A message edge is dotted, ends in an open square at the call node, and names the receive; its receipt stands at its end. It has no head: no join reads it.
**Why:** messages are a relation outside the graph's edges (foundations §1).
**Held by:** a reader, until the screenshot test `message-edge`.

### DS-GRAPH-008 Regions are framed

A map's region is framed from its map to its collect. A region that a receive, or a root node that stays open, opens is framed open at its right end, since it runs to the end of the graph. A node in a region shows its count per tag (9 / 14) and an item strip.
**Why:** tags are the hardest idea of the model to see.
**Held by:** a reader, until the screenshot test `region-frames`.

### DS-GRAPH-009 Every graph has a table twin

The firings table holds what the graph shows, in reading order, and keyboard and screen reader reach it in one move.
**Why:** a drawn graph is not a text equivalent (WCAG 1.1.1, 1.3.1).
**Held by:** a reader, until the accessibility test `graph-table-twin`.
