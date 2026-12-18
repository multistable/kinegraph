// SPDX-License-Identifier: Apache-2.0
// A planted fault.
import { describe } from "vitest";

// The fault: no test in it runs.
describe.skip("one", () => {});
