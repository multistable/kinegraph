// SPDX-License-Identifier: Apache-2.0
//! The one order of what a value does not meet, with the order in which two pointers are
//! compared. A pointer that the package's path text writes is read where an unmet or an unread
//! is made, by [`Pointer::read_leniently`], since the package writes a reference's target as the
//! schema wrote it, a `~` that escapes nothing among it. Every other pointer is built from the
//! root, a step at a time.

use std::cmp::Ordering;

use pointer::{Pointer, array_index};

use crate::Unmet;

/// Compares two unmets in the one order of what a value does not meet: by `at`, then by
/// `keyword_at`, then by `keyword`'s text, then a keyword that this schema writes before one
/// that a draft's own schema writes, and then one of the value before one of a key, which a
/// `$ref` to the same `$defs` can give at the same place. Two unmets that tie there are equal, and no order of keys
/// changes the list: `expected` is compared as held or not, since two unmets that hold one at
/// the same `keyword_at` hold the same value, this schema's at that pointer; and `found` is not
/// compared, since it is read from the value at `at`, so two unmets with one `at` find alike.
/// Each unmet is taken apart by name, so that a member added later does not build until it has
/// its place here.
pub(crate) fn in_order(one: &Unmet, other: &Unmet) -> Ordering {
    let Unmet {
        at,
        keyword,
        keyword_at,
        expected,
        found: _,
        of_a_key,
    } = one;
    let Unmet {
        at: other_at,
        keyword: other_keyword,
        keyword_at: other_keyword_at,
        expected: other_expected,
        found: _,
        of_a_key: other_of_a_key,
    } = other;
    compare(at, other_at)
        .then_with(|| compare(keyword_at, other_keyword_at))
        .then_with(|| keyword.cmp(other_keyword))
        .then_with(|| expected.is_none().cmp(&other_expected.is_none()))
        .then_with(|| of_a_key.cmp(other_of_a_key))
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
