// SPDX-License-Identifier: Apache-2.0
// A planted fault.
/** Asks for each, one after another. */
export async function ask(all: readonly string[]): Promise<void> {
  for (const one of all) {
    // The fault: each call waits for the one before it.
    await fetch(one);
  }
}
