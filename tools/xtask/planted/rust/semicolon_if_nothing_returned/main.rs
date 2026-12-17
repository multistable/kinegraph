// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {
    // The fault: of clippy's group `pedantic`.
    drop(String::new())
}
