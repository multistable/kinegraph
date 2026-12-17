// SPDX-License-Identifier: Apache-2.0
/** Returns the name in a text of JSON. */
export function name(text: string): string {
  // The fault: what `JSON.parse` returns is `any`.
  return JSON.parse(text);
}
