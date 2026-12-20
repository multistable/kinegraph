// SPDX-License-Identifier: Apache-2.0
// The handbook's section of the parts of state: every shape of a mark in the tone that the system
// canvas draws it in, a mark in each tone and at each size, chips of a run's statuses and of what a
// running run waits for, and labels. Its words are samples, as a board's are.
import type { ReactElement, ReactNode } from "react";

import {
  Chip,
  Label,
  type Look,
  Mark,
  type Shape,
  SHAPES,
  type Size,
  type Tone,
  TONES,
} from "../state/index.ts";

/** The tone that the system canvas draws each shape in. */
const DRAWN_IN: Readonly<Record<Shape, Tone>> = {
  hollow: "quiet",
  "half-lit": "running",
  solid: "settled",
  "cross-cut": "failed",
  "one-bar": "quiet",
  "two-bars": "failed",
  "clock-hand": "failed",
  dashed: "quiet",
  struck: "failed",
  "arrow-out": "settled",
  hourglass: "settled",
  "square-in-square": "settled",
  diamond: "person",
  "barred-diamond": "person",
  "double-bar": "settled",
  "inset-filled": "settled",
  "inset-bar": "quiet",
  "inset-cross": "failed",
};

/** The three sizes. */
const SIZES: readonly Size[] = ["regular", "small", "tiny"];

/** A run that is running. */
const RUNNING: Look = { shape: "half-lit", tone: "running", word: "running" };

/** A run's seven statuses, as the system canvas draws them. */
const STATUSES: readonly Look[] = [
  { shape: "hollow", tone: "quiet", word: "pending" },
  RUNNING,
  { shape: "solid", tone: "settled", word: "completed" },
  { shape: "cross-cut", tone: "failed", word: "failed" },
  { shape: "one-bar", tone: "quiet", word: "cancelled" },
  { shape: "two-bars", tone: "failed", word: "terminated" },
  { shape: "clock-hand", tone: "failed", word: "timed_out" },
];

/** What a running run may wait for, as the system canvas draws it. */
const OPEN: readonly Look[] = [
  { shape: "arrow-out", tone: "settled", word: "job" },
  { shape: "hourglass", tone: "settled", word: "timer" },
  { shape: "square-in-square", tone: "settled", word: "called run" },
  { shape: "diamond", tone: "person", word: "approval" },
  { shape: "barred-diamond", tone: "person", word: "held firing" },
  { shape: "double-bar", tone: "settled", word: "process" },
];

/** A returns desk's labels, invented: each a name and a text. */
const LABELS: readonly (readonly [string, string])[] = [
  ["channel", "web"],
  ["desk", "returns"],
  ["region", "eu-west"],
];

/** A part, with what it is beneath it. */
function Specimen({
  name,
  children,
}: {
  readonly name: string;
  readonly children: ReactNode;
}): ReactElement {
  return (
    <div className="hb-specimen">
      {children}
      <span className="k-mono-s">{name}</span>
    </div>
  );
}

/** The parts of state: marks, tones and sizes, chips and labels. */
export function StateSection(): ReactElement {
  return (
    <section className="hb-section">
      <h3 className="k-display-m">State</h3>
      <h4 className="k-caption">mark: a state&apos;s shape, in the tone it is drawn in</h4>
      <div className="hb-specimens">
        {SHAPES.map((shape) => (
          <Specimen key={shape} name={shape}>
            <Mark shape={shape} tone={DRAWN_IN[shape]} />
          </Specimen>
        ))}
      </div>
      <h4 className="k-caption">tones: what a state is drawn in</h4>
      <div className="hb-specimens">
        {TONES.map((tone) => (
          <Specimen key={tone} name={tone}>
            <Mark shape="solid" tone={tone} />
          </Specimen>
        ))}
      </div>
      <h4 className="k-caption">a mark&apos;s three sizes</h4>
      <div className="hb-specimens">
        {SIZES.map((size) => (
          <Specimen key={size} name={size}>
            <Mark shape="half-lit" tone="running" size={size} />
          </Specimen>
        ))}
      </div>
      <h4 className="k-caption">chip: a state, with its open kind</h4>
      <div className="hb-specimens">
        {STATUSES.map((state) => (
          <Chip key={state.word} state={state} />
        ))}
      </div>
      <div className="hb-specimens">
        {OPEN.map((open) => (
          <Chip key={open.word} state={RUNNING} open={open} />
        ))}
      </div>
      <h4 className="k-caption">label: a run&apos;s label, name and text</h4>
      <div className="hb-specimens">
        {LABELS.map(([name, text]) => (
          <Label key={name} name={name} text={text} />
        ))}
      </div>
    </section>
  );
}
