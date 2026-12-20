// SPDX-License-Identifier: Apache-2.0
// A mark: a state's shape in its tone, as the boards of the system canvas draw it, in a box of 16 by
// 16. A mark is hidden from assistive technology, since its word stands beside it on every node,
// chip and row (DS-STATE-001).
import type { ReactElement } from "react";

import type { Shape, Tone } from "./look.ts";

/** How large a mark is drawn: the kit's regular mark, or its small or its tiny one. */
export type Size = "regular" | "small" | "tiny";

/** The square that most shapes are drawn on. */
const SQUARE = <rect className="s" x="2" y="2" width="12" height="12" />;
/** The diamond of what waits for a person. */
const DIAMOND = <path className="d" d="M8 1.2 L14.8 8 L8 14.8 L1.2 8 Z" />;

/** The lines and fills of each shape. */
const GEOMETRY: Readonly<Record<Shape, ReactElement>> = {
  hollow: SQUARE,
  "half-lit": (
    <>
      {SQUARE}
      <rect className="n" x="2" y="2" width="6" height="12" />
    </>
  ),
  solid: <rect className="f" x="2" y="2" width="12" height="12" />,
  "cross-cut": (
    <>
      <rect className="f" x="2" y="2" width="12" height="12" />
      <path className="c" d="M5 5 L11 11 M11 5 L5 11" />
    </>
  ),
  "one-bar": (
    <>
      {SQUARE}
      <path className="s" d="M5 8 L11 8" />
    </>
  ),
  "two-bars": (
    <>
      {SQUARE}
      <path className="s" d="M5 6 L11 6 M5 10 L11 10" />
    </>
  ),
  "clock-hand": (
    <>
      {SQUARE}
      <path className="s" d="M8 4.5 L8 8 L11 9.5" />
    </>
  ),
  dashed: <rect className="s dash" x="2" y="2" width="12" height="12" />,
  struck: (
    <>
      {SQUARE}
      <path className="s" d="M3 13 L13 3" />
    </>
  ),
  "arrow-out": (
    <>
      <rect className="s" x="1.5" y="3.5" width="9" height="9" />
      <path className="t" d="M10 8 L15 8 M12.5 5.5 L15 8 L12.5 10.5" />
    </>
  ),
  hourglass: <path className="t" d="M3 2 L13 2 L8 8 L13 14 L3 14 L8 8 Z" />,
  "square-in-square": (
    <>
      <rect className="t" x="1.5" y="1.5" width="13" height="13" />
      <rect className="n" x="5" y="5" width="6" height="6" />
    </>
  ),
  diamond: DIAMOND,
  "barred-diamond": (
    <>
      {DIAMOND}
      <path className="b" d="M4.8 8 L11.2 8" />
    </>
  ),
  "double-bar": (
    <>
      {SQUARE}
      <path className="t" d="M5.5 4 L5.5 12 M8.5 4 L8.5 12" />
    </>
  ),
  "inset-filled": <rect className="n" x="3" y="3" width="10" height="10" />,
  "inset-bar": (
    <>
      <rect className="s" x="3" y="3" width="10" height="10" />
      <path className="s" d="M5.5 8 L10.5 8" />
    </>
  ),
  "inset-cross": (
    <>
      <rect className="n" x="3" y="3" width="10" height="10" />
      <path className="c" d="M5.5 5.5 L10.5 10.5 M10.5 5.5 L5.5 10.5" />
    </>
  ),
};

/** Returns a mark's classes: the mark, its tone, then its size where it is not the regular one. */
function classes(tone: Tone, size: Size): string {
  switch (size) {
    case "regular":
      return `k-mark k-tone-${tone}`;
    case "small":
      return `k-mark k-tone-${tone} k-mark--small`;
    case "tiny":
      return `k-mark k-tone-${tone} k-mark--tiny`;
  }
}

/** A state's mark: its shape in its tone, at a size, hidden from assistive technology. */
export function Mark({
  shape,
  tone,
  size = "regular",
}: {
  readonly shape: Shape;
  readonly tone: Tone;
  readonly size?: Size;
}): ReactElement {
  return (
    <svg className={classes(tone, size)} viewBox="0 0 16 16" aria-hidden="true">
      {GEOMETRY[shape]}
    </svg>
  );
}
