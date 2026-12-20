// SPDX-License-Identifier: Apache-2.0
// The handbook's start: the page's stylesheet, the handbook's own layout, and the handbook in the
// page's one element, or in one of its own where the page has none.
// oxlint-disable-next-line import/no-unassigned-import -- a stylesheet is imported for what it draws
import "kinegraph-design-system/page.css";
// oxlint-disable-next-line import/no-unassigned-import -- a stylesheet is imported for what it draws
import "./handbook.css";

import { createRoot } from "react-dom/client";

import { Handbook } from "./handbook.tsx";

/** Returns the page's element `root`, or one of its own, at the end of the page's body. */
function place(): Element {
  const root = document.querySelector("#root");
  if (root !== null) {
    return root;
  }
  const made = document.createElement("div");
  document.body.append(made);
  return made;
}

createRoot(place()).render(<Handbook />);
