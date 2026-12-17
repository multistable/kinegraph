// SPDX-License-Identifier: Apache-2.0
// Written from `contracts/schemas/describe.v1.json`, and never by hand, by:
//     pnpm --dir ui --filter @kinegraph/client run generate

/**
 * A part of the program with its own words and its own code.
 */
export type Context = "intake" | "rehearsals" | "runs" | "releases" | "graphs" | "access";

/**
 * What the program says of itself.
 */
export interface Description {
  /**
   * The program's name.
   */
  name: string;
  /**
   * The version of the program, which is the version of its wheel, its image and its chart too.
   */
  version: string;
  /**
   * The contexts that the program is designed in, from the top down. One is listed before it has code.
   */
  contexts: Context[];
}
