// SPDX-License-Identifier: Apache-2.0
/** Returns many words. */
// The fault: it holds more than 80 lines.
export function words(): string[] {
  return [
    "one line of many", // 80 times
  ];
}
