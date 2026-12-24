// SPDX-License-Identifier: Apache-2.0
// The release copies this file beside the client's built package and applies `read` to the answer of `describe`: there its import reads the package, and here the source.
import type { Program } from "kinegraph/describe";

/** The answer of `describe`, typed by the client's `Program`. */
export const read = (said: Program): Program => said;
