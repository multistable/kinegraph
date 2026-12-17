// SPDX-License-Identifier: Apache-2.0
// A planted fault.
/** Returns the name in a text of JSON. */
export function name(text: string): string {
  // The fault: what `JSON.parse` returns is `any`.
  return JSON.parse(text);
}
