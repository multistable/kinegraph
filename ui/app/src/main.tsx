// SPDX-License-Identifier: Apache-2.0
// The page's start: it is shown at once, and again when the server has answered.
import { createRoot } from "react-dom/client";

import { ask } from "./shell/ask.ts";
import { Page } from "./shell/page.tsx";

const place = document.getElementById("root");
if (place === null) {
  throw new Error("index.html has no element `root` for the page");
}
const root = createRoot(place);
root.render(<Page said={{ state: "asked" }} />);
root.render(<Page said={await ask()} />);
