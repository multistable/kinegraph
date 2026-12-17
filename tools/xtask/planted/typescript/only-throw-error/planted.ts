// SPDX-License-Identifier: Apache-2.0
/** Fails. */
export function fail(why: string): never {
  // The fault: a text has no class to tell it by.
  throw why;
}
