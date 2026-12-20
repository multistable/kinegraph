---
covers:
  - ui/design-system/foundations/tokens.json
  - ui/design-system/fonts
---

# Type

Holds the three open faces, the scale, and how ids, values and instants are written.

### DS-TYPE-001 11 px is the floor, for captions alone

Engraved captions and a node's kind line are 11 px; every other text is 12 px or more. A size comes from the type scale of `tokens.json`.
**Why:** dense pages stay readable.
**Held by:** the lint `type-floor`, over every stylesheet: no size under 11 px written in px, in `font-size` or as the size of `font`; the rest, a reader; on a board, the test "a colour, a face or a size of a board's own is refused" in `ui/tools/tests/boards.test.ts`; in `tokens.json`, the test "a field that the schema refuses is said once, at its path" in `ui/tools/tests/schema.test.ts`; that 11 px is for captions and kind lines alone, a reader.

### DS-TYPE-002 Three open faces, served by the program

Saira Condensed for the system's own headings, B612 for sentences, captions and buttons, Azeret Mono for ids, values and readouts; all three under the SIL Open Font License 1.1. The program serves their files, unmodified, with their licences; the page asks no font host. Saira carries the reserved font name "Saira", so its file ships exactly as published, never subset or renamed.
**Why:** open fonts only, and no request leaves for a third party.
**Held by:** the test "each face has its file and its open licence, and the sheet carries both" in `ui/tools/tests/sheet.test.ts`; that the page makes no outside request, a reader, until the unit test `fonts-open-and-served`.

### DS-TYPE-003 Ids and values stay as written

Run ids, node ids, kinds, ports, keys, labels and digests are mono, never upper-cased, translated or reworded. A digest is shortened in its middle (`sha256:3b9e…41c0`), whole on focus and on copy; a node's long kind is cut in its middle too. No other id is cut: a column is as wide as its ids, or the id wraps. A status keeps its spelling on a readout too.
**Why:** an id retyped from a screen must match.
**Held by:** a reader, until the unit test `values-as-written`, of the shortener and of the parts that show a value.

### DS-TYPE-004 Captions are engraved

The names of fields, panels and columns are the `caption` style: B612 bold, 11 px, upper case, 0.14 em apart, muted. A value is never engraved.
**Why:** the instrument's voice, kept to names.
**Held by:** a reader, until the unit test `caption-part`: every field, panel and column head names its caption through the kit.

### DS-TYPE-005 Instants in UTC, said once

Instants are UTC: today's as 09:02:15, an older one as 18 Dec 09:02, with the zone in each table's head and the whole instant on focus. Durations read 2 h 14 min, 41 s, 0.4 s. No time that changes as it is read ("2 hours ago").
**Why:** one clock with the logs and the command line; no zone guessed per person.
**Held by:** a reader, until the unit test `instants-in-utc`, of the formatters.
