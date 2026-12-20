# Sign-off record: the runs canvas

Signed off by the maintainer on 2026-12-20: "I approve, build it".

The sign-off covers the canvas as drawn: `canvas.json`, its four boards (`R01-Runs` draws the list in light, `R02-States` every state of it, `R03-RunsDark` the list in dark, and `R04-RunsNarrow` the list at 390 px), and the stylesheet that they link, `ds/kinegraph/kinegraph.css`, which is the system canvas's own, byte for byte. Every file is kept here byte for byte as signed off.

## The eight additions to the system

Eight classes that the boards define in their own style, each named by its post-it (DS-BOARD-004), are signed off with the canvas, and so join the kit:

- `shell-bar`: the shell's bar, on every page: the system's name, the space, the places, who is signed in and Sign out.
- `shell-place`: a place in the shell's bar.
- `shell-place--on`: the place that the page is in, underlined.
- `filter-chip`: a chip that opens a choice of what the list is found by, and in an open choice is one option of it.
- `filter-chip--set`: a `filter-chip` that holds a choice, or an option that is chosen, ringed in ink.
- `narrow-scroll`: at 390 px, a row that does not wrap and scrolls sideways: the places, the filters, the tabs.
- `stack-row`: at 390 px, a table's row folded into lines, each line a cell or two.
- `stack-row--on`: a `stack-row` that is selected, with the closing bar of a selected row.

## What the boards decide

Each is a post-it's decision, signed off with the canvas:

- **No count of runs by status is drawn** (`R02-States`): the call that finds runs answers a list and no count, so the list is found by status.
- **"Status · open"** (`R01-Runs`): a run's status, then the kinds of its open that a person answers, and where there is none, each kind that is open.
- **"Started by"** (`R01-Runs`): the record's own fields, which are who started it by name, the trigger of a request at the door, or the run that called it.
- **The list's place** (`R01-Runs`): `runs`, in the shell's bar, opens the list, and a run's id opens its page.
- **Lists are read on request** (`R01-Runs`): "Read again" reads the list once more, and "Read more" its next part (DS-COND-004).
- **At 390 px** (`R04-RunsNarrow`): the places, the filters and the tabs scroll sideways; what waits for a person comes before the list; each run folds into a `stack-row` of three lines, and drops who started it, which the run's page says.
- **Left out of dark and narrow** (`R04-RunsNarrow`): the states of `R02-States` are drawn once, at 1440 px in light, since dark and narrow draw the list as it is most often seen.
- **Drawn by the system, and not again here** (`R02-States`): nothing waits for a person, `internal_error`, and signed out, which the system's board `S11-Conditions` draws.

## Left open by the sign-off

`R04-RunsNarrow` leaves one point to the maintainer: below which width the list folds. The board draws the fold at 390 px, and says only that it is where the width is less than the table needs. The words of the sign-off name no width, so the point stays open until the maintainer settles it.

## A word that differs from the system canvas's

These boards say "held firing", as the specification does. Twelve boards of the system canvas say "held step": they are older than the specification's word, and are kept as signed off.
