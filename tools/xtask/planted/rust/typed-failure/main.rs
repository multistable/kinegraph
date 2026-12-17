// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {
    let _ = fail();
}

/// Fails.
// The fault: a caller can tell it by its words alone.
fn fail() -> Result<(), String> {
    Err(std::env::args().collect())
}
