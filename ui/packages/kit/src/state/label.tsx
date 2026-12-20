// SPDX-License-Identifier: Apache-2.0
// A label of a run: its name, then its text, as the boards of the system canvas draw it.
import type { ReactElement } from "react";

/** A run's label: its name, muted, then its text. */
export function Label({
  name,
  text,
}: {
  readonly name: string;
  readonly text: string;
}): ReactElement {
  return (
    <span className="k-label">
      <span className="k-label-name">{name}</span>
      <span className="k-label-text">{text}</span>
    </span>
  );
}
