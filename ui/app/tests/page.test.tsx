// SPDX-License-Identifier: Apache-2.0
// The page as HTML, with no browser.
import type { Description } from "kinegraph/describe";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";

import { Page } from "../src/shell/page.tsx";

/**
 * The page shows each thing that the program says of itself, by its name.
 *
 * Scenario: the server answered a description with a version of its own and two contexts.
 *
 * Expected behavior:
 * - the name, the version and the contexts are shown, each after its own word, the contexts in their order.
 */
test("the page shows each field of the description", () => {
  const description: Description = {
    name: "kinegraph",
    version: "1.2.3",
    contexts: ["runs", "graphs"],
  };

  const html = renderToStaticMarkup(<Page said={{ state: "answered", description }} />);

  expect(html).toContain(
    "<dl><dt>Name</dt><dd>kinegraph</dd><dt>Version</dt><dd>1.2.3</dd><dt>Contexts</dt><dd><ul><li>runs</li><li>graphs</li></ul></dd></dl>",
  );
});

/**
 * A page that has no description says why, and shows no field.
 *
 * Scenario: the server was asked and has not answered yet; then it refused the call.
 *
 * Expected behavior:
 * - the first says that the server was asked;
 * - the second says what the server answered;
 * - neither holds a list of fields.
 */
test("a page with no description says why", () => {
  const asked = renderToStaticMarkup(<Page said={{ state: "asked" }} />);
  const refused = renderToStaticMarkup(
    <Page said={{ state: "refused", why: "it answered 503" }} />,
  );

  expect(asked).toContain("The server was asked what it is.");
  expect(refused).toContain("The server did not say what it is: it answered 503.");
  expect(asked + refused).not.toContain("<dl>");
});
