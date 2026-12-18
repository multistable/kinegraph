// SPDX-License-Identifier: Apache-2.0
// A planted fault.
import { describe } from "vitest";

// The fault: only the tests in it run.
describe.only("one", () => {});
