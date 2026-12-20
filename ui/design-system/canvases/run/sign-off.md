# Sign-off record: the run canvas

Signed off by the maintainer on 2026-12-20: "I approve, build it".

The sign-off covers the canvas as drawn: `canvas.json`, its six boards (`P01-Run` draws the page in light, `P02-Statuses` each status of a run, `P03-Acts` the acts and the conditions, `P04-Tabs` the other tabs, `P05-RunDark` the page in dark, and `P06-RunNarrow` the page at 390 px), and the stylesheet that they link, `ds/kinegraph/kinegraph.css`, which is the system canvas's own, byte for byte. Every file is kept here byte for byte as signed off.

## The seven additions to the system

Seven classes that the boards define in their own style, each named by its post-it (DS-BOARD-004), are signed off with the canvas, and so join the kit. Six are the runs canvas's too:

- `shell-bar`: the shell's bar, on every page: the system's name, the space, the places, who is signed in and Sign out.
- `shell-place`: a place in the shell's bar.
- `shell-place--on`: the place that the page is in, underlined.
- `narrow-scroll`: at 390 px, a row that does not wrap and scrolls sideways: the places, the filters, the tabs.
- `stack-row`: at 390 px, a table's row folded into lines, each line a cell or two.
- `stack-row--on`: a `stack-row` that is selected, with the closing bar of a selected row.
- `payload-scroll`: at 390 px, a payload (`k-json`) whose lines are wider than the screen scrolls sideways.

## What the boards decide

Each is a post-it's decision, signed off with the canvas:

- **An agent's replies are not drawn** (`P01-Run`): a reply's text and the transcript are the process's state, and no record holds them. The page shows what the record holds of each reply: the turns taken, each use as the job or the approval that it asked for, each report as its token, each say, and the done text.
- **No mark for a script** (`P01-Run`): on a server in development a script may answer a turn where the model's service would. A record does not say which answered, so the page draws no mark for it.
- **"Status · open"** (`P01-Run`): a run's chip, a node and a firing's row name the open kinds that a person answers, and where there is none, each kind that is open.
- **The answer's form** (`P01-Run`, and `P03-Acts`, state 5): a question's answer is asked for by its answer schema. An enum is a choice of its values, and any other schema a field for the value as JSON. "Provide" sends it, and "Decline" answers none.
- **A viewer's stop** (`P03-Acts`): drawn with what the system has, the off act (DS-KIT-002) on a stop button, since the system draws the guarded stop (DS-KIT-001) in no off state.
- **At 390 px** (`P06-RunNarrow`): the graph is read as its table, whose rows fold into `stack-row`s; what waits for a person comes first, with each answer's form whole; a payload's lines scroll sideways. A firing's row drops its tag and its attempts, and the selected firing's panel says both.
- **Dark and narrow draw the page as it is most often seen** (`P06-RunNarrow`): each status, the acts and the conditions, and the other tabs are drawn once, at 1440 px in light, on boards 2, 3 and 4.
- **Drawn by the system, and not again here** (`P03-Acts`): the verdicts duplicate, taken and full, which the system's board `S09-Messages` draws, and a run with nothing that waits for a person, which `S11-Conditions` draws.

## Left open by the sign-off

Two post-its leave a point to the maintainer. The words of the sign-off settle neither, so each stays open until the maintainer settles it:

- **From which width the graph is drawn again** (`P06-RunNarrow`). The board draws the page at 390 px with the graph read as its table.
- **An off state of the guarded stop** (`P03-Acts`). Until there is one, a viewer's stop is drawn as the board draws it.

## A word that differs from the system canvas's

These boards say "held firing", as the specification does. Twelve boards of the system canvas say "held step": they are older than the specification's word, and are kept as signed off.
