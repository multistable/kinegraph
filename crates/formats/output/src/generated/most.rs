// SPDX-License-Identifier: Apache-2.0
//! The most of a published number, which its schema states in the place of the format that its type wrote (types §2.6): a whole number held in 32 bits is at most 4,294,967,295, and every other number at most [`MOST_AGREED`], 2^53 − 1, the last whole number on which every reader of JSON agrees. So a reader in another language refuses a number past its most, as the engine's reader does.
//!
//! It states no least: the type of a number of no sign states 0 itself, a whole number of no zero 1, and a range a least of its own.

use number::{MOST_AGREED, MOST_AGREED_DOUBLE};
use serde_json::{Map, Value};

/// Takes out of `object`, one schema, the format that its type wrote, and states in its place the most that the format says: 4,294,967,295 of `uint32`, and [`MOST_AGREED`] of `uint64`, `uint` and `double`. A most that the type states already is kept where it is the less, the two compared as doubles, as a reader of JSON compares them. Of any other format of a number it states none: a type held in 8 or 16 bits states its own most, its greatest, which no page gives (types §2.6), and `every_published_number_but_a_value_states_its_least_and_its_most` refuses the file that holds it; one whose range states a lesser most, as a refusing reply's status does, keeps that most.
pub(crate) fn state_most(object: &mut Map<String, Value>) {
    let Some(Value::String(format)) = object.remove("format") else {
        return;
    };
    let (most, most_double) = match format.as_str() {
        "uint32" => (u64::from(u32::MAX), f64::from(u32::MAX)),
        "uint64" | "uint" | "double" => (MOST_AGREED, MOST_AGREED_DOUBLE),
        _ => return,
    };
    let stated = object.get("maximum").and_then(Value::as_f64);
    if stated.is_none_or(|stated| stated > most_double) {
        object.insert("maximum".to_owned(), Value::from(most));
    }
}
