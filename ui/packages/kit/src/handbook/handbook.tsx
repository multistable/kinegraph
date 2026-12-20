// SPDX-License-Identifier: Apache-2.0
// The handbook: every part of the kit, in each of its states, shown once on each theme's ground. It
// is the page that a person or a session reads before drawing or building a screen; Vite serves it
// on request, and the program never does. Each area of the kit has its section, and a part that
// the kit gains joins its section in the change that adds it.
import type { ReactElement } from "react";

import { StateSection } from "./state.tsx";

/** A theme of the design system, as its stylesheet names it. */
export type Theme = "light" | "dark";

/** The kit in one theme: every section of the handbook, on that theme's ground. */
export function Sheet({ theme }: { readonly theme: Theme }): ReactElement {
  return (
    <div className="hb-sheet" data-theme={theme}>
      <h2 className="k-display-l">{theme}</h2>
      <StateSection />
    </div>
  );
}

/** The handbook: what it is, then the kit in light and in dark. */
export function Handbook(): ReactElement {
  return (
    <main className="hb-page">
      <h1 className="k-display-xl">The kit</h1>
      <p className="k-text-m">
        Every part of the kit, in each of its states, as the signed-off boards draw it: once in
        light and once in dark. The words are samples.
      </p>
      <Sheet theme="light" />
      <Sheet theme="dark" />
    </main>
  );
}
