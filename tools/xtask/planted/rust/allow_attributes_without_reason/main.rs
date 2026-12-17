// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {
    // The fault: nothing says why.
    #[expect(unused_variables)]
    let answer = 1;
}
