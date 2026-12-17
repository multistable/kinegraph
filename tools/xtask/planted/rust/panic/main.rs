// SPDX-License-Identifier: Apache-2.0
//! A planted fault.

fn main() {
    match std::env::args().next() {
        Some(name) => drop(name),
        // The fault: a failure is a value.
        None => panic!("the program has no name"),
    }
}
