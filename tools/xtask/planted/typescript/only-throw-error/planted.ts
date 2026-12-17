// SPDX-License-Identifier: Apache-2.0
// A planted fault.
/** Fails. */
export function fail(why: string): never {
  // The fault: a text has no class to tell it by.
  throw why;
}
