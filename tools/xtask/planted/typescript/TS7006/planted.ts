// SPDX-License-Identifier: Apache-2.0
// A planted fault.
/** Returns how long a text is. */
// The fault: the parameter has no type.
function length(text): number {
  return String(text).length;
}

/** The length of one. */
export const one: number = length("1");
