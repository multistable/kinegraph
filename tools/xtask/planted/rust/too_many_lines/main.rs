// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

// The fault: it holds 81 lines.
fn main() {
    std::thread::yield_now(); // 80 times
    std::thread::yield_now();
}
