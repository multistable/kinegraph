---
covers:
  - ui/design-system/components/kit.css
---

# Empty, error and out of reach

Holds what a page shows while it reads, when it holds nothing, and when it cannot reach the server.

### DS-COND-001 Out of reach keeps what it has

When a read fails, the page keeps what it holds and says so: "out of reach · record 142, read 09:41:07 utc". It hatches the readouts, tries again, sooner first, and Read now asks at once.
**Why:** a team reads the last known state rather than a blank.
**Held by:** a reader, until the end-to-end test `out-of-reach-keeps-what-it-has`.

### DS-COND-002 Empty says what would fill it

An empty place says what would fill it, and offers the one act that does, where the role holds it.
**Why:** an empty place is the first thing a new team sees.
**Held by:** a reader.

### DS-COND-003 Reading shows its frame

While a place is read it shows its frame and the word Reading, without shimmer; after 2 s it says what it is reading.
**Why:** DS-MOTION-001; and no layout jumps when the answer comes.
**Held by:** a reader, until the unit test `reading-shows-its-frame`.

### DS-COND-004 Lists are read on request; a run keeps up

A list of runs says when it was read and offers Read again. Only a run's page keeps up with its record.
**Why:** a stream and a held read are of one run (API §6). No call waits for a list to change, and the screen makes no way of its own.
**Held by:** a reader, until the unit test `lists-read-on-request`.
