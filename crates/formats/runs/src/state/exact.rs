// SPDX-License-Identifier: Apache-2.0
//! Where a value read and the value written again first differ, as a pointer.

use std::collections::BTreeSet;

use pointer::Pointer;
use serde_json::Value;

/// Returns the place at which `read` and `written` first differ, or none where they are equal. An object's keys are taken in the order of their texts, a list's items in their order, and a key or an item that one holds and the other does not is a difference at its own place.
pub(super) fn first_difference(read: &Value, written: &Value) -> Option<Pointer> {
    differs(read, written, &Pointer::root())
}

/// Returns the first place below `at` at which the two values differ.
fn differs(read: &Value, written: &Value, at: &Pointer) -> Option<Pointer> {
    match (read, written) {
        (Value::Object(read), Value::Object(written)) => {
            let keys: BTreeSet<&String> = read.keys().chain(written.keys()).collect();
            keys.into_iter()
                .find_map(|key| match (read.get(key), written.get(key)) {
                    (Some(read), Some(written)) => differs(read, written, &at.key(key)),
                    _ => Some(at.key(key)),
                })
        }
        (Value::Array(read), Value::Array(written)) => {
            (0..read.len().max(written.len())).find_map(|index| {
                match (read.get(index), written.get(index)) {
                    (Some(read), Some(written)) => differs(read, written, &at.index(index)),
                    _ => Some(at.index(index)),
                }
            })
        }
        _ => (read != written).then(|| at.clone()),
    }
}
