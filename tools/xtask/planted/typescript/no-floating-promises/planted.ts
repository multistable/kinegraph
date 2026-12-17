// SPDX-License-Identifier: Apache-2.0
/** Returns nothing, later. */
export async function ask(): Promise<void> {
  await fetch("/");
}

/** Says that it asks. */
export function begin(): string {
  // The fault: nothing waits for the promise.
  ask();
  return "begun";
}
