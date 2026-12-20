<!-- Written from `tokens.json` and `contrast.json` by `pnpm --dir ui run gen`, never by hand. -->

# Design tokens

Every design token of [`tokens.json`](tokens.json), the one source of the design tokens, and the contrast in each theme of every pair that [`contrast.json`](contrast.json) lists. An alias is shown with the value that it comes to.

## `color`

| Design token           | Layer     | Light                                   | Dark                                    | Usage                                                                                  |
| ---------------------- | --------- | --------------------------------------- | --------------------------------------- | -------------------------------------------------------------------------------------- |
| `paper-50`             | raw       | `#f1efe9`                               | `#f1efe9`                               | Raw. The lightest paper: dark theme's ink and every plate's figures.                   |
| `paper-100`            | raw       | `#f6f5f1`                               | `#f6f5f1`                               | Raw. Light theme's surface.                                                            |
| `paper-200`            | raw       | `#e6e4dd`                               | `#e6e4dd`                               | Raw. Light theme's ground.                                                             |
| `stone-400`            | raw       | `#a9a69d`                               | `#a9a69d`                               | Raw. Dark theme's muted ink.                                                           |
| `stone-500`            | raw       | `#8e8b81`                               | `#8e8b81`                               | Raw. Light theme's rule.                                                               |
| `stone-600`            | raw       | `#7d7a71`                               | `#7d7a71`                               | Raw. Light theme's frame.                                                              |
| `stone-700`            | raw       | `#504e46`                               | `#504e46`                               | Raw. Light theme's muted ink.                                                          |
| `graphite-400`         | raw       | `#72767d`                               | `#72767d`                               | Raw. Dark theme's frame.                                                               |
| `graphite-600`         | raw       | `#55585e`                               | `#55585e`                               | Raw. Dark theme's rule.                                                                |
| `graphite-700`         | raw       | `#34363a`                               | `#34363a`                               | Raw. The hatching on a readout that is out of reach.                                   |
| `graphite-800`         | raw       | `#232528`                               | `#232528`                               | Raw. Dark theme's surface.                                                             |
| `graphite-900`         | raw       | `#17181a`                               | `#17181a`                               | Raw. Dark theme's ground.                                                              |
| `graphite-950`         | raw       | `#0b0c0d`                               | `#0b0c0d`                               | Raw. Dark theme's plate.                                                               |
| `carbon-950`           | raw       | `#111111`                               | `#111111`                               | Raw. Light theme's ink; ink on amber in both themes.                                   |
| `white`                | raw       | `#ffffff`                               | `#ffffff`                               | Raw. Ink on the light theme's failure fill.                                            |
| `amber-300`            | raw       | `#ffb23d`                               | `#ffb23d`                               | Raw. Dark theme's signal written as text.                                              |
| `amber-500`            | raw       | `#ff9a00`                               | `#ff9a00`                               | Raw. The one amber, a fill in both themes.                                             |
| `amber-800`            | raw       | `#8a4f00`                               | `#8a4f00`                               | Raw. Light theme's signal written as text.                                             |
| `blue-300`             | raw       | `#7cb4ff`                               | `#7cb4ff`                               | Raw. Dark theme's progress.                                                            |
| `blue-700`             | raw       | `#0a52a0`                               | `#0a52a0`                               | Raw. Light theme's progress.                                                           |
| `red-300`              | raw       | `#ff6f61`                               | `#ff6f61`                               | Raw. Dark theme's failure.                                                             |
| `red-700`              | raw       | `#bd150b`                               | `#bd150b`                               | Raw. Light theme's failure.                                                            |
| `ground`               | meaning   | `{paper-200}` `#e6e4dd`                 | `{graphite-900}` `#17181a`              | Meaning. The page behind every panel.                                                  |
| `surface`              | meaning   | `{paper-100}` `#f6f5f1`                 | `{graphite-800}` `#232528`              | Meaning. Panels, rows and the modules of a graph.                                      |
| `ink`                  | meaning   | `{carbon-950}` `#111111`                | `{paper-50}` `#f1efe9`                  | Meaning. Text, settled marks and taken edges; 4.5:1 on ground and surface.             |
| `ink-muted`            | meaning   | `{stone-700}` `#504e46`                 | `{stone-400}` `#a9a69d`                 | Meaning. Captions and meta; what did not happen. 4.5:1 on ground and surface.          |
| `frame`                | meaning   | `{stone-600}` `#7d7a71`                 | `{graphite-400}` `#72767d`              | Meaning. Outlines a person needs to see: 3:1 on ground and surface (WCAG 1.4.11).      |
| `rule`                 | meaning   | `{stone-500}` `#8e8b81`                 | `{graphite-600}` `#55585e`              | Meaning. Dividers that carry nothing alone; decor, never the only mark.                |
| `signal`               | meaning   | `{amber-500}` `#ff9a00`                 | `{amber-500}` `#ff9a00`                 | Meaning. Amber: a person is needed. A fill only, always edged in on-signal.            |
| `on-signal`            | meaning   | `{carbon-950}` `#111111`                | `{carbon-950}` `#111111`                | Meaning. Text, marks and the edge on a signal fill.                                    |
| `signal-text`          | meaning   | `{amber-800}` `#8a4f00`                 | `{amber-300}` `#ffb23d`                 | Meaning. The signal written as text or a mark on ground or surface; 4.5:1.             |
| `progress`             | meaning   | `{blue-700}` `#0a52a0`                  | `{blue-300}` `#7cb4ff`                  | Meaning. Work in flight, and nothing else; 4.5:1 on ground and surface.                |
| `failure`              | meaning   | `{red-700}` `#bd150b`                   | `{red-300}` `#ff6f61`                   | Meaning. Failed work; 4.5:1 on ground and surface.                                     |
| `on-failure`           | meaning   | `{white}` `#ffffff`                     | `{carbon-950}` `#111111`                | Meaning. Text and marks on a failure fill.                                             |
| `plate`                | meaning   | `{carbon-950}` `#111111`                | `{graphite-950}` `#0b0c0d`              | Meaning. A readout's display plate, dark in both themes.                               |
| `on-plate`             | meaning   | `{paper-50}` `#f1efe9`                  | `{paper-50}` `#f1efe9`                  | Meaning. A readout's figures.                                                          |
| `lamp-settled`         | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. The mark of succeeded and completed, and of a message admitted or sent.     |
| `lamp-running`         | component | `{progress}` `{blue-700}` `#0a52a0`     | `{progress}` `{blue-300}` `#7cb4ff`     | Component. The mark of running.                                                        |
| `lamp-failed`          | component | `{failure}` `{red-700}` `#bd150b`       | `{failure}` `{red-300}` `#ff6f61`       | Component. The mark of failed, upstream_failed, terminated and timed_out.              |
| `lamp-quiet`           | component | `{ink-muted}` `{stone-700}` `#504e46`   | `{ink-muted}` `{stone-400}` `#a9a69d`   | Component. The mark of pending, skipped and cancelled, and of what a rule turned away. |
| `lamp-person`          | component | `{signal}` `{amber-500}` `#ff9a00`      | `{signal}` `{amber-500}` `#ff9a00`      | Component. The fill of an approval's or a held firing's diamond.                       |
| `lamp-person-edge`     | component | `{on-signal}` `{carbon-950}` `#111111`  | `{on-signal}` `{carbon-950}` `#111111`  | Component. The edge and bar of that diamond.                                           |
| `lamp-person-text`     | component | `{signal-text}` `{amber-800}` `#8a4f00` | `{signal-text}` `{amber-300}` `#ffb23d` | Component. An approval or a held firing named in words on a panel.                     |
| `lamp-cut`             | component | `{on-failure}` `{white}` `#ffffff`      | `{on-failure}` `{carbon-950}` `#111111` | Component. The cross cut out of a filled failed mark.                                  |
| `node-fill`            | component | `{surface}` `{paper-100}` `#f6f5f1`     | `{surface}` `{graphite-800}` `#232528`  | Component. A node's face.                                                              |
| `node-edge`            | component | `{frame}` `{stone-600}` `#7d7a71`       | `{frame}` `{graphite-400}` `#72767d`    | Component. A node's edge at rest: pending, or a kind of its own.                       |
| `node-edge-settled`    | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. A node's edge once it succeeded.                                            |
| `node-person-fill`     | component | `{signal}` `{amber-500}` `#ff9a00`      | `{signal}` `{amber-500}` `#ff9a00`      | Component. A node's face while a person is needed.                                     |
| `node-person-ink`      | component | `{on-signal}` `{carbon-950}` `#111111`  | `{on-signal}` `{carbon-950}` `#111111`  | Component. Words, marks and edge on that face.                                         |
| `edge-taken`           | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. A taken edge.                                                               |
| `edge-not-taken`       | component | `{ink-muted}` `{stone-700}` `#504e46`   | `{ink-muted}` `{stone-400}` `#a9a69d`   | Component. An edge not taken, dashed.                                                  |
| `edge-failed`          | component | `{failure}` `{red-700}` `#bd150b`       | `{failure}` `{red-300}` `#ff6f61`       | Component. A failed edge, crossed at its middle.                                       |
| `edge-unsettled`       | component | `{frame}` `{stone-600}` `#7d7a71`       | `{frame}` `{graphite-400}` `#72767d`    | Component. An edge not settled yet, with a hollow head.                                |
| `region-frame`         | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. The frame of a region.                                                      |
| `ring`                 | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. The focus ring, on every control, in both themes.                           |
| `button-fill`          | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. A primary button's face.                                                    |
| `button-ink`           | component | `{ground}` `{paper-200}` `#e6e4dd`      | `{ground}` `{graphite-900}` `#17181a`   | Component. A primary button's word.                                                    |
| `button-edge`          | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. Every button's edge and raise but the primary's in dark.                    |
| `button-primary-raise` | component | `{ink}` `{carbon-950}` `#111111`        | `{frame}` `{graphite-400}` `#72767d`    | Component. A primary button's raise: frame in dark, where its face is ink.             |
| `button-person-fill`   | component | `{signal}` `{amber-500}` `#ff9a00`      | `{signal}` `{amber-500}` `#ff9a00`      | Component. The face of the answer that moves a person's wait on: Approve, Run again.   |
| `button-person-ink`    | component | `{on-signal}` `{carbon-950}` `#111111`  | `{on-signal}` `{carbon-950}` `#111111`  | Component. Its word and edge.                                                          |
| `button-quiet-fill`    | component | `{surface}` `{paper-100}` `#f6f5f1`     | `{surface}` `{graphite-800}` `#232528`  | Component. A quiet button's face.                                                      |
| `button-stop-fill`     | component | `{failure}` `{red-700}` `#bd150b`       | `{failure}` `{red-300}` `#ff6f61`       | Component. Stop's and Fail's face.                                                     |
| `button-stop-ink`      | component | `{on-failure}` `{white}` `#ffffff`      | `{on-failure}` `{carbon-950}` `#111111` | Component. Their word.                                                                 |
| `field-fill`           | component | `{surface}` `{paper-100}` `#f6f5f1`     | `{surface}` `{graphite-800}` `#232528`  | Component. A field's face.                                                             |
| `field-edge`           | component | `{frame}` `{stone-600}` `#7d7a71`       | `{frame}` `{graphite-400}` `#72767d`    | Component. A field's edge.                                                             |
| `field-edge-invalid`   | component | `{failure}` `{red-700}` `#bd150b`       | `{failure}` `{red-300}` `#ff6f61`       | Component. A field's edge when what it holds is refused.                               |
| `panel-fill`           | component | `{surface}` `{paper-100}` `#f6f5f1`     | `{surface}` `{graphite-800}` `#232528`  | Component. A panel's face.                                                             |
| `panel-edge`           | component | `{rule}` `{stone-500}` `#8e8b81`        | `{rule}` `{graphite-600}` `#55585e`     | Component. A panel's edge: decor; the caption names the panel.                         |
| `hatch`                | component | `{frame}` `{stone-600}` `#7d7a71`       | `{frame}` `{graphite-400}` `#72767d`    | Component. Hatching: a lowered guard, a placeholder.                                   |
| `readout-plate`        | component | `{plate}` `{carbon-950}` `#111111`      | `{plate}` `{graphite-950}` `#0b0c0d`    | Component. A readout's plate.                                                          |
| `readout-figure`       | component | `{on-plate}` `{paper-50}` `#f1efe9`     | `{on-plate}` `{paper-50}` `#f1efe9`     | Component. A readout's figures.                                                        |
| `readout-lit`          | component | `{signal}` `{amber-500}` `#ff9a00`      | `{signal}` `{amber-500}` `#ff9a00`      | Component. A readout's figures when a person is needed.                                |
| `readout-edge`         | component | `{plate}` `{carbon-950}` `#111111`      | `{frame}` `{graphite-400}` `#72767d`    | Component. A readout plate's edge: frame in dark, where the plate meets a dark ground. |
| `readout-hatch`        | component | `{graphite-700}` `#34363a`              | `{graphite-700}` `#34363a`              | Component. The hatching on a readout that is out of reach.                             |
| `tab-on-fill`          | component | `{ink}` `{carbon-950}` `#111111`        | `{ink}` `{paper-50}` `#f1efe9`          | Component. A selected tab, or a port that is active.                                   |
| `tab-on-ink`           | component | `{surface}` `{paper-100}` `#f6f5f1`     | `{surface}` `{graphite-800}` `#232528`  | Component. Its word.                                                                   |

## Contrast

| Pair                                 | Needs               | Light | Dark  | Draws                                                   |
| ------------------------------------ | ------------------- | ----- | ----- | ------------------------------------------------------- |
| `ink` beside `ground`                | 4.5 : 1             | 14.84 | 15.45 | text                                                    |
| `ink` beside `surface`               | 4.5 : 1             | 17.31 | 13.36 | text                                                    |
| `ink-muted` beside `ground`          | 4.5 : 1             | 6.55  | 7.30  | text                                                    |
| `ink-muted` beside `surface`         | 4.5 : 1             | 7.64  | 6.31  | text                                                    |
| `signal-text` beside `ground`        | 4.5 : 1             | 5.16  | 9.89  | text                                                    |
| `signal-text` beside `surface`       | 4.5 : 1             | 6.02  | 8.55  | text                                                    |
| `progress` beside `ground`           | 4.5 : 1             | 6.05  | 8.32  | text                                                    |
| `progress` beside `surface`          | 4.5 : 1             | 7.06  | 7.19  | text                                                    |
| `failure` beside `ground`            | 4.5 : 1             | 5.04  | 6.51  | text                                                    |
| `failure` beside `surface`           | 4.5 : 1             | 5.88  | 5.63  | text                                                    |
| `on-signal` beside `signal`          | 4.5 : 1             | 8.88  | 8.88  | text                                                    |
| `on-failure` beside `failure`        | 4.5 : 1             | 6.41  | 6.92  | text                                                    |
| `button-ink` beside `button-fill`    | 4.5 : 1             | 14.84 | 15.45 | text                                                    |
| `tab-on-ink` beside `tab-on-fill`    | 4.5 : 1             | 17.31 | 13.36 | text                                                    |
| `on-plate` beside `plate`            | 4.5 : 1             | 16.42 | 17.03 | text                                                    |
| `readout-lit` beside `readout-plate` | 4.5 : 1             | 8.88  | 9.21  | text                                                    |
| `frame` beside `ground`              | 3 : 1               | 3.37  | 3.89  | a node at rest, a field's edge, an edge not settled     |
| `frame` beside `surface`             | 3 : 1               | 3.93  | 3.37  | the same, on a panel                                    |
| `ink` beside `ground`                | 3 : 1               | 14.84 | 15.45 | a taken edge, a settled lamp                            |
| `ink` beside `surface`               | 3 : 1               | 17.31 | 13.36 | the same, on a panel                                    |
| `ring` beside `ground`               | 3 : 1               | 14.84 | 15.45 | the focus ring                                          |
| `ring` beside `surface`              | 3 : 1               | 17.31 | 13.36 | the focus ring, on a panel                              |
| `on-signal` beside `signal`          | 3 : 1               | 8.88  | 8.88  | the edge and marks on an amber fill                     |
| `ink-muted` beside `ground`          | 3 : 1               | 6.55  | 7.30  | a not-taken edge, a skipped or cancelled lamp           |
| `ink-muted` beside `surface`         | 3 : 1               | 7.64  | 6.31  | the same, on a panel                                    |
| `progress` beside `surface`          | 3 : 1               | 7.06  | 7.19  | a running lamp and outline                              |
| `failure` beside `surface`           | 3 : 1               | 5.88  | 5.63  | a failed lamp, outline and edge                         |
| `signal-text` beside `surface`       | 3 : 1               | 6.02  | 8.55  | amber written as a mark on a panel                      |
| `signal` beside `ground`             | nothing: decoration | 1.67  | 8.35  | an amber fill: its dark edge carries it (DS-COLOUR-005) |
| `rule` beside `ground`               | nothing: decoration | 2.68  | 2.49  | a divider: decor                                        |
| `rule` beside `surface`              | nothing: decoration | 3.12  | 2.15  | a divider: decor                                        |

## `type`

| Face      | Font stack                                      |
| --------- | ----------------------------------------------- |
| `display` | `'Saira Condensed', 'Arial Narrow', sans-serif` |
| `text`    | `B612, system-ui, sans-serif`                   |
| `mono`    | `'Azeret Mono', ui-monospace, monospace`        |

| Family            | File                                 | Weight  | Style  |
| ----------------- | ------------------------------------ | ------- | ------ |
| `Saira Condensed` | `fonts/SairaCondensed-ExtraBold.ttf` | 800     | normal |
| `B612`            | `fonts/B612-Regular.ttf`             | 400     | normal |
| `B612`            | `fonts/B612-Bold.ttf`                | 700     | normal |
| `Azeret Mono`     | `fonts/AzeretMono-Variable.ttf`      | 100 900 | normal |

| Style            | Face      | Size | Line height | Weight | Letter spacing | Usage                                                                                   |
| ---------------- | --------- | ---- | ----------- | ------ | -------------- | --------------------------------------------------------------------------------------- |
| `k-display-xl`   | `display` | 72px | 1           | 800    | 0.01em         | Upper case. The system's own title alone.                                               |
| `k-display-l`    | `display` | 40px | 1           | 800    | 0.01em         | Upper case. A page's or a sheet's head.                                                 |
| `k-display-m`    | `display` | 26px | 1           | 800    | 0.01em         | Upper case. An empty or refused place's heading.                                        |
| `k-text-l`       | `text`    | 16px | 1.45        | 400    |                | What an approval asks; a refusal's title.                                               |
| `k-text-m`       | `text`    | 14px | 1.45        | 400    |                | Sentences on a panel; a regular row.                                                    |
| `k-text-s`       | `text`    | 12px | 1.45        | 400    |                | Help under a field; why an act is off.                                                  |
| `k-button-text`  | `text`    | 14px | 1           | 700    | 0.08em         | Upper case. A button's word; 12px on a small button.                                    |
| `k-caption`      | `text`    | 11px | 1.3         | 700    | 0.14em         | Upper case, ink-muted: the engraved names of fields, panels and columns. Never a value. |
| `k-mono-readout` | `mono`    | 34px | 1.05        | 700    |                | A readout's figures on its plate.                                                       |
| `k-mono-title`   | `mono`    | 26px | 1.1         | 700    |                | A run's id at the head of its page.                                                     |
| `k-mono-m`       | `mono`    | 14px | 1.4         | 400    |                | Values in a form; ids in a regular row.                                                 |
| `k-mono-node`    | `mono`    | 13px | 1.3         | 700    |                | A node's id.                                                                            |
| `k-mono-s`       | `mono`    | 12px | 1.5         | 400    |                | Dense rows, chips, payloads, a node's state line.                                       |
| `k-kind-line`    | `mono`    | 11px | 1.3         | 400    |                | A node's kind as the document writes it; a port's tab. The floor, with caption.         |

## `shadow`

| Design token    | Light             | Dark              | Usage                                                                            |
| --------------- | ----------------- | ----------------- | -------------------------------------------------------------------------------- |
| `raise`         | `0 3px 0 #111111` | `0 3px 0 #f1efe9` | A button standing proud: its edge colour, 3px down. Nothing else casts a shadow. |
| `raise-primary` | `0 3px 0 #111111` | `0 3px 0 #72767d` | A primary button's raise; frame in dark, where its face is ink.                  |

## `spacing`

| Design token | Value  | Usage                                                       |
| ------------ | ------ | ----------------------------------------------------------- |
| `space-4`    | `4px`  | Inside a part: a mark and its word.                         |
| `space-8`    | `8px`  | The unit: between parts in a row.                           |
| `space-12`   | `12px` | Between a caption and what it names; inside a panel's head. |
| `space-16`   | `16px` | A panel's padding; between rows of parts.                   |
| `space-24`   | `24px` | Between panels.                                             |
| `space-32`   | `32px` | A page's side margin on a narrow screen.                    |
| `space-48`   | `48px` | Between a page's sections; a page's side margin.            |
| `space-64`   | `64px` | Around an empty place's words.                              |

## `radius`

| Design token     | Value | Usage                                              |
| ---------------- | ----- | -------------------------------------------------- |
| `radius-plate`   | `2px` | A readout's plate, a port's tab, a small tag.      |
| `radius-control` | `3px` | Buttons, fields, chips and the modules of a graph. |
| `radius-panel`   | `6px` | Panels, the guard and a page's head.               |

## `line`

| Design token   | Value   | Usage                                                   |
| -------------- | ------- | ------------------------------------------------------- |
| `line-hair`    | `1px`   | Table rules, chips, a dark readout plate's edge.        |
| `line-quiet`   | `1.5px` | Edges not taken and not settled; a port's tab.          |
| `line-regular` | `2px`   | Nodes, fields, buttons, panels, taken and failed edges. |
| `line-closing` | `4px`   | The thick left edge of a port that closes its node.     |
| `ring-width`   | `3px`   | The focus ring's width.                                 |
| `ring-offset`  | `2px`   | The gap between a focused part and its ring.            |

## `size`

| Design token      | Value  | Usage                                                            |
| ----------------- | ------ | ---------------------------------------------------------------- |
| `target-min`      | `24px` | The least height and width of any control or row (WCAG 2.5.8).   |
| `row-dense`       | `24px` | A dense row: firings, items, tokens, attempts, messages.         |
| `row-regular`     | `36px` | A regular row: runs, deployments, forms.                         |
| `control-small`   | `32px` | A small button, in a row or a panel's head; the keep-up control. |
| `field-height`    | `40px` | A one-line field.                                                |
| `control`         | `44px` | A regular button; the stop.                                      |
| `node-min-height` | `62px` | A node's least height: kind, id and state line.                  |
| `mark-tiny`       | `10px` | A state's mark in a node's item strip.                           |
| `mark-small`      | `12px` | A state's mark in a chip or a row.                               |
| `mark`            | `16px` | A state's mark on a node.                                        |
| `raise-depth`     | `3px`  | How far a button stands proud, and travels when pressed.         |

## `duration`

| Design token     | Value   | Usage                                                                  |
| ---------------- | ------- | ---------------------------------------------------------------------- |
| `motion-press`   | `60ms`  | A pressed button travels its raise down, and back on release.          |
| `motion-state`   | `80ms`  | A state changes: a lamp lights, a word changes, an edge settles. Once. |
| `motion-open`    | `120ms` | A panel or the stop's guard opens. Once.                               |
| `motion-reduced` | `0ms`   | Every duration while the system asks for reduced motion.               |

## `easing`

| Design token | Value                         | Usage                                         |
| ------------ | ----------------------------- | --------------------------------------------- |
| `ease-state` | `linear`                      | A state's change and a press.                 |
| `ease-open`  | `cubic-bezier(0, 0, 0.38, 1)` | Opening: slowing as it arrives, no overshoot. |
