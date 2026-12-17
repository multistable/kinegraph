// SPDX-License-Identifier: Apache-2.0
// A planted fault.
/** Returns the name in an answer. */
export function name(answer: unknown): string {
  // The fault: nothing has looked whether the answer is a name.
  return answer as string;
}
