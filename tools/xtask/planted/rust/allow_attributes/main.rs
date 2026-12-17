// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {
    // The fault: it stays when it silences nothing.
    #[allow(unused_variables, reason = "it is planted")]
    let answer = 1;
}
