// SPDX-License-Identifier: Apache-2.0
//! The one order in which two pointers are compared, and the pointer that the package's path
//! text writes. Every other pointer is built from the root, a step at a time.

use std::cmp::Ordering;

use pointer::{Pointer, Step, array_index};

/// One step of a pointer as it is compared: a step written as a whole number with no leading
/// zero, a list's index or an object's key alike, is read as that number and comes before every
/// other step; the rest by text.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Order {
    /// A step written as a whole number with no leading zero.
    Number(usize),
    /// Any other step, as its text.
    Text(String),
}

/// Returns how `step` is compared.
fn order(step: String) -> Order {
    match array_index(&step) {
        Some(number) => Order::Number(number),
        None => Order::Text(step),
    }
}

/// Compares two pointers step by step, so that a pointer comes before every pointer below it.
pub(crate) fn compare(one: &Pointer, other: &Pointer) -> Ordering {
    one.steps().map(order).cmp(other.steps().map(order))
}

/// Returns the pointer that the package's path text writes, which is a pointer as RFC 6901
/// writes one: each of its steps, read back as the RFC reads one, written again.
pub(crate) fn from_path(text: &str) -> Pointer {
    let steps: Vec<Step> = (text.split('/').skip(1))
        .map(|step| Step::Key(step.replace("~1", "/").replace("~0", "~")))
        .collect();
    Pointer::of(&steps)
}
