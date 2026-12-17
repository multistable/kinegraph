// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {
    // The fault: the compiler checks nothing there.
    unsafe { std::hint::assert_unchecked(true) };
}
