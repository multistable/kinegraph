// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {
    let answer = std::env::args().next();
    // The fault: a failure is a value, and this panics.
    drop(answer.unwrap());
}
