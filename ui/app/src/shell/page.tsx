// SPDX-License-Identifier: Apache-2.0
// The one page: each thing that the program says of itself, by its name, with the browser's own styles.
import type { Description } from "kinegraph/describe";

import type { Said } from "./ask.ts";

/** The page, as it stands with the server. */
export function Page({ said }: { readonly said: Said }) {
  return (
    <main>
      <h1>kinegraph</h1>
      {shown(said)}
    </main>
  );
}

/** Returns what the page shows of where it stands with the server. */
function shown(said: Said) {
  switch (said.state) {
    case "asked":
      return <p>The server was asked what it is.</p>;
    case "answered":
      return <Described description={said.description} />;
    case "refused":
      return <p role="alert">The server did not say what it is: {said.why}.</p>;
  }
}

/** What the program says of itself. */
function Described({ description }: { readonly description: Description }) {
  return (
    <dl>
      <dt>Name</dt>
      <dd>{description.name}</dd>
      <dt>Version</dt>
      <dd>{description.version}</dd>
      <dt>Licence</dt>
      <dd>{description.licence}</dd>
      <dt>Contexts</dt>
      <dd>
        <ul>
          {description.contexts.map((context) => (
            <li key={context}>{context}</li>
          ))}
        </ul>
      </dd>
    </dl>
  );
}
