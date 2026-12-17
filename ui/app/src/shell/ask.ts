// SPDX-License-Identifier: Apache-2.0
// The page's one call: what the program says of itself. The call moves to the client library for TypeScript once that makes calls; today it holds the type alone.
import type { Description } from "kinegraph/describe";

/** Where the page stands with the server: each case holds what the page shows of it, and no more. */
export type Said =
  | { readonly state: "asked" }
  | { readonly state: "answered"; readonly description: Description }
  | { readonly state: "refused"; readonly why: string };

/** Asks the server that served the page what the program says of itself. Any failure is an answer too, so that the page shows it. */
export async function ask(): Promise<Said> {
  try {
    const answer = await fetch("/v1/describe");
    if (!answer.ok) {
      return { state: "refused", why: `it answered ${answer.status}` };
    }
    const description = (await answer.json()) as Description;
    return { state: "answered", description };
  } catch (error) {
    return { state: "refused", why: String(error) };
  }
}
