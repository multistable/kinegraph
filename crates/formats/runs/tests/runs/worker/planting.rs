// SPDX-License-Identifier: Apache-2.0
//! How a test plants a fault in a JSON value: a member set, taken out or changed at a pointer, and an object written as the list of its members' values. The tests of the formats' crates read them from here.

use serde_json::Value;

/// Returns `value` with the member `member` of what `parent`, a JSON Pointer, leads to set to `to`, or taken out where `to` is none: a key of an object, or the index of an item of a list, which is set.
///
/// # Panics
///
/// Where `parent` leads nowhere, or to a value that holds no such member to set or to take out, so that a test whose fault or value cannot be planted fails there, and never judges a value that does not hold it.
pub(crate) fn with(value: &Value, parent: &str, member: &str, to: Option<Value>) -> Value {
    let mut value = value.clone();
    let planted = match (value.pointer_mut(parent), to) {
        (Some(Value::Object(members)), Some(to)) => {
            members.insert(member.to_owned(), to);
            true
        }
        (Some(Value::Object(members)), None) => members.remove(member).is_some(),
        (Some(Value::Array(items)), Some(to)) => {
            match member
                .parse()
                .ok()
                .and_then(|index: usize| items.get_mut(index))
            {
                Some(item) => {
                    *item = to;
                    true
                }
                None => false,
            }
        }
        (Some(_) | None, _) => false,
    };
    assert!(
        planted,
        "nothing can be planted at {member:?} under {parent:?}"
    );
    value
}

/// Returns `value` written as the list of its members' values in their order, as serde reads a struct from a list; an empty list where it is no object.
pub(crate) fn as_list(value: &Value) -> Value {
    let members = value
        .as_object()
        .into_iter()
        .flat_map(|members| members.values().cloned());
    Value::Array(members.collect())
}
