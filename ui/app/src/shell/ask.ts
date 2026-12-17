// SPDX-License-Identifier: Apache-2.0
// The page's one call: what the program says of itself. The call moves to the client library for TypeScript once that makes calls; today it holds the type alone.
import type { Description } from "kinegraph/describe";

/** Where the page stands with the server: each case holds what the page shows of it, and no more. */
export type Said =
  | { readonly state: "asked" }
  | { readonly state: "answered"; readonly description: Description }
  | { readonly state: "refused"; readonly why: string };

/** Asks the server that served the page what the program says of itself. A refusal, a call that is cut off and an answer that is no description are each given as a refusal, so that the page shows them. A call that nothing ends leaves the page as it is, saying that the server was asked. */
export async function ask(): Promise<Said> {
  try {
    const answer = await fetch("/v1/describe");
    if (!answer.ok) {
      return { state: "refused", why: `it answered ${answer.status}` };
    }
    const said: unknown = await answer.json();
    if (!isDescription(said)) {
      return { state: "refused", why: "its answer is no description" };
    }
    return { state: "answered", description: said };
  } catch (error) {
    return { state: "refused", why: String(error) };
  }
}

/** Says whether an answer is a description, by the one field that the page goes through as a list. */
function isDescription(said: unknown): said is Description {
  return (
    typeof said === "object" && said !== null && "contexts" in said && Array.isArray(said.contexts)
  );
}
