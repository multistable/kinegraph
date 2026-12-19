// SPDX-License-Identifier: Apache-2.0
//! Files planted with one fault each, against the schemas that must refuse them: documents, and manifests with the lock file; and files planted with one right value each, which they must take.

mod admitted;
mod documents;
mod manifests;

use serde_json::Value;

use crate::schemas::File;

/// Returns `value` with `new` at the key `key` of the object at `pointer`, or none where no object is there.
fn planted(mut value: Value, pointer: &str, key: &str, new: Value) -> Option<Value> {
    value
        .pointer_mut(pointer)?
        .as_object_mut()?
        .insert(key.to_owned(), new);
    Some(value)
}

/// Returns each case's fault that its schema did not refuse: `base` with that one fault planted, which should not pass.
///
/// A case whose fault cannot be planted is returned too, since nothing was refused.
fn passed(
    file: File,
    base: &Value,
    cases: &[(&str, &str, &str, Value)],
) -> Result<Vec<String>, String> {
    let mut passed = Vec::new();
    for (fault, pointer, key, new) in cases {
        match planted(base.clone(), pointer, key, new.clone()) {
            Some(value) if !file.complaints(&value)?.is_empty() => {}
            Some(_) => passed.push((*fault).to_owned()),
            None => passed.push(format!("{fault}, which could not be planted")),
        }
    }
    Ok(passed)
}

/// Returns each case's value that its schema refused: `base` with that one right value planted, which should pass.
///
/// A case whose value cannot be planted is returned too, since nothing passed.
fn refused(
    file: File,
    base: &Value,
    cases: &[(&str, &str, &str, Value)],
) -> Result<Vec<String>, String> {
    let mut refused = Vec::new();
    for (value_named, pointer, key, new) in cases {
        match planted(base.clone(), pointer, key, new.clone()) {
            Some(value) if file.complaints(&value)?.is_empty() => {}
            Some(_) => refused.push((*value_named).to_owned()),
            None => refused.push(format!("{value_named}, which could not be planted")),
        }
    }
    Ok(refused)
}
