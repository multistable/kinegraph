// SPDX-License-Identifier: Apache-2.0
//! The one order of what a value does not meet, with the order in which two pointers are
//! compared, and the pointer that the package's path text writes. Every other pointer is built
//! from the root, a step at a time.

use std::cmp::Ordering;

use found::Found;
use pointer::{Pointer, Step, array_index};

use crate::Unmet;

/// Compares two unmets in the one order of what a value does not meet: by `at`, then by
/// `keyword_at`, then by `keyword`'s text, then a keyword that this schema writes before one
/// that a draft's own schema writes, and then by what was found. Every member is compared, so
/// two unmets that tie are equal, and no order of keys changes the list. `expected` is compared
/// as held or not: two unmets that hold one at the same `keyword_at` hold the same value, this
/// schema's at that pointer. Each unmet is taken apart by name, so that a member added later
/// does not build until it has its place here.
pub(crate) fn in_order(one: &Unmet, other: &Unmet) -> Ordering {
    let Unmet {
        at,
        keyword,
        keyword_at,
        expected,
        found,
    } = one;
    let Unmet {
        at: other_at,
        keyword: other_keyword,
        keyword_at: other_keyword_at,
        expected: other_expected,
        found: other_found,
    } = other;
    compare(at, other_at)
        .then_with(|| compare(keyword_at, other_keyword_at))
        .then_with(|| keyword.cmp(other_keyword))
        .then_with(|| expected.is_none().cmp(&other_expected.is_none()))
        .then_with(|| rank(*found).cmp(&rank(*other_found)))
}

/// Returns where a kind found comes among the others: JSON's six in the order in which [`Found`]
/// lists them, and then `Missing`.
const fn rank(found: Found) -> u8 {
    match found {
        Found::Null => 0,
        Found::Boolean => 1,
        Found::Number => 2,
        Found::String => 3,
        Found::Array => 4,
        Found::Object => 5,
        Found::Missing => 6,
    }
}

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
fn compare(one: &Pointer, other: &Pointer) -> Ordering {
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
