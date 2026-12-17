// SPDX-License-Identifier: Apache-2.0
// A planted fault.
type Said = { readonly state: "asked" } | { readonly state: "refused" };

/** Returns what to show. */
export function shown(said: Said): string {
  // The fault: the `default` hides a case that has no line.
  switch (said.state) {
    case "asked":
      return "asked";
    default:
      return "";
  }
}
