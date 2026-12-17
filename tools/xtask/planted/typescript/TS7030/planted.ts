// SPDX-License-Identifier: Apache-2.0
// A planted fault.
type Said = { readonly state: "asked" } | { readonly state: "refused" };

// The fault: one way through returns nothing.
function shown(said: Said) {
  if (said.state === "asked") {
    return "asked";
  }
}

/** What to show of a refusal. */
export const refused: string | undefined = shown({ state: "refused" });
