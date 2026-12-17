// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

// The fault: it silences nothing.
#[expect(unused_variables, reason = "one was not read once")]
fn main() {}
