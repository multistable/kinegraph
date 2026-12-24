# Sign-off record: the system canvas

Signed off by the maintainer on 2026-12-19: "I approved, the design system looks great".

The sign-off covers the canvas as drawn: `canvas.json`, its eighteen boards (`S00-Overview` to `S13-Words` draw the system, and `S14-RunLight` to `S17-ListDark` are specimens), and the stylesheet that they link, `ds/kinegraph/kinegraph.css`. Every file is kept here byte for byte as signed off, but `S13-Words`, changed since on the maintainer's word, as "Changed since the sign-off" says.

## The 11 departures

Eleven design rules move something that the chosen direction drew, each from what it drew to what the canvas draws. They are signed off with the canvas:

- **DS-COLOUR-001:** Send a message, Start a run and the selected tab were amber → ink.
- **DS-COLOUR-002:** the unused role ok (`#1d6a33` / `#7fd18f`) is dropped.
- **DS-COLOUR-004:** line `#8e8b81` / `#55585e` → frame `#7d7a71` (3.37 : 1) / `#72767d` (3.37 : 1 on surface).
- **DS-GRAPH-002:** the caption JOB → the kind as written, such as `shop.check_stock@2`.
- **DS-GRAPH-004:** no unsettled edge was drawn, and a failed edge was a line ending in a cross → a cross at the middle, the edge kept.
- **DS-KIT-004:** the plate was ink → a colour of its own, dark in both themes; "waits on you" → "waits for a person", the specification's words for a held step.
- **DS-MOTION-001:** the running lamp blinked at 1 Hz → steady.
- **DS-STATE-002:** the state "waiting" → the phase running, with an open approval or a held step.
- **DS-TYPE-001:** the node's kind line, 10 px → 11 px.
- **DS-TYPE-003:** the readout said RUNNING, and the run's id stood in the display face → mono, as written.
- **DS-WORDS-001:** the node's caption said JOB → the node's kind.

## The four words of the board `S13-Words`

The screen's own words, which the board `S13-Words`, titled "sheet 13", put for a decision, are signed off with the canvas:

- "waits for a person": a readout's and a list's caption.
- "keeping up", "paused", "out of reach": the control that keeps up with a record.
- "Read again", "Read now", "Read more": a list's and a page's acts.
- "Reading": a place being read.

## Older than the repository's layout

The Overview board (`S00-Overview`) says that the design rules go into `rules/<area>.md`. The board is older than the repository's layout, and is kept as signed off: the leaves stand in `foundations/`, `components/`, `patterns/` and `words/`, as [`README.md`](../../README.md) maps them.

## Older than the stream

The boards `S01-Rules` and `S05-Motion` name one held read, answered within 60 s, as the way a run page keeps up with its record, and `S01-Rules` gives a run's read as the one read that waits for change. Both are older than the stream of a run's updates, and are kept as signed off: [DS-MOTION-002](../../foundations/motion.md) and [DS-COND-004](../../patterns/conditions.md) state the rules as they stand. The maintainer's word on keeping both, on 2026-12-20: "approved".

The board `S13-Words` gives "a reader that keeps up with a run" as words of API §6. The page holds them only where it says why there is a stream. The board is of the same age, and keeps those words as signed off.

## Changed since the sign-off

Five rows of the board `S13-Words` are changed since the sign-off, each to say what the pages say today, and nothing else of the board is changed:

- The row of the kinds lists `if_else` no more, since kinegraph carries no kind of that name ([kinds](../../../../docs/spec/kinds.md) §1). The maintainer's word on taking it off, on 2026-12-24: "I agree".
- Four rows of what is never said now say what the [api](../../../../docs/spec/api.md) page (§11) and the [record](../../../../docs/spec/record.md) page (§9) say: "response" is said "reply", where the board said "answer"; "event stream, live feed" is said "a stream of updates", where it said "an update, which a reader asks for"; "history, timeline (of a run)", said "its record", is now "history (of a run), timeline", said "its record; the record, read by its instants"; and "error code (of a refusal)" is now "error type (of a refusal)", still said "reason". The maintainer's word on changing the four, on 2026-12-24: "yes I approve".
