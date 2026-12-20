// SPDX-License-Identifier: Apache-2.0
// A chip: a state, and beside it what its run waits for, where it waits; each its small mark in its
// tone, then its word, as the boards of the system canvas draw them.
import type { ReactElement } from "react";

import type { Look } from "./look.ts";
import { Mark } from "./mark.tsx";

/** A state, with the open kind that its run waits for where it has one, after a `·`. */
export function Chip({
  state,
  open,
}: {
  readonly state: Look;
  readonly open?: Look;
}): ReactElement {
  return (
    <span className="k-chip">
      <span className={`k-inline k-tone-${state.tone}`}>
        <Mark shape={state.shape} tone={state.tone} size="small" />
        {state.word}
      </span>
      {open === undefined ? undefined : (
        <>
          <span className="k-chip-sep">·</span>
          <Mark shape={open.shape} tone={open.tone} size="small" />
          <span className={`k-tone-${open.tone}`}>{open.word}</span>
        </>
      )}
    </span>
  );
}
