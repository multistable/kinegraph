// SPDX-License-Identifier: Apache-2.0
// A planted fault.
/** Returns whether the server answers. */
export function answers(): Promise<boolean> {
  return fetch("/").then(
    (answer) => answer.ok,
    // The fault: what is thrown is `any` here.
    (error) => error === undefined,
  );
}
