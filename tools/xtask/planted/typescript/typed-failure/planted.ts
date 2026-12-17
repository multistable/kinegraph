// SPDX-License-Identifier: Apache-2.0
/** Fails. */
export function fail(why: string): never {
  // The fault: a caller can tell it by its words alone.
  throw new Error(why);
}
