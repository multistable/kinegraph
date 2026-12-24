// SPDX-License-Identifier: Apache-2.0
// The release copies this file beside the client's built package and applies `read` to the description of the program, what `kinegraph describe` gives under `program`: there its import reads the package, and here the source.
import type { Program } from "kinegraph/describe";

/** The description of the program, typed by the client's `Program`. */
export const read = (said: Program): Program => said;
