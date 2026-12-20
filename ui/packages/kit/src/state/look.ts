// SPDX-License-Identifier: Apache-2.0
// How the kit draws a state: the shape of its mark, its tone and its word. These are the kit's own
// looks, as the system canvas draws them; which look a run's status, a firing's phase or an open
// kind takes is the screens' to say, from the client library's types.

/**
 * Every shape of a mark. Each differs from every other in form or fill, so that a state reads
 * without colour (DS-STATE-001): the squares of a state, the marks of what a run waits for, and the
 * inset squares of a message's receipt, each named as the board that draws it describes it.
 */
export const SHAPES = [
  "hollow",
  "half-lit",
  "solid",
  "cross-cut",
  "one-bar",
  "two-bars",
  "clock-hand",
  "dashed",
  "struck",
  "arrow-out",
  "hourglass",
  "square-in-square",
  "diamond",
  "barred-diamond",
  "double-bar",
  "inset-filled",
  "inset-bar",
  "inset-cross",
] as const;

/** A mark's shape: one of `SHAPES`. */
export type Shape = (typeof SHAPES)[number];

/** Every tone: what a state is drawn in, as the kit's classes `k-tone-` give it. */
export const TONES = ["settled", "running", "failed", "quiet", "person"] as const;

/** A tone: one of `TONES`. */
export type Tone = (typeof TONES)[number];

/** How the kit draws a state: its mark's shape, its tone, and the word that stands beside it. */
export interface Look {
  readonly shape: Shape;
  readonly tone: Tone;
  readonly word: string;
}
