// SPDX-License-Identifier: Apache-2.0
// A planted fault.
/** Returns the first word. */
export function first(words: readonly string[]): string {
  // The fault: the `!` says what the compiler does not know.
  return words[0]!;
}
