// SPDX-License-Identifier: Apache-2.0
//! Files planted with one fault each, against the schemas that must refuse them: documents, and manifests with the lock file; and files planted with one right value each, which they must take.

mod admitted;
mod characters;
mod documents;
mod expressions;
mod forms;
mod manifests;
mod missing;
mod operators;

use serde_json::Value;

use crate::schemas::{File, with};

/// Returns each case's fault that its schema did not refuse: `base` with that one fault planted at the key `key` of what `pointer` leads to, which should not pass.
///
/// A case whose fault cannot be planted fails the test, as [`with`] says.
fn passed(
    file: File,
    base: &Value,
    cases: &[(&str, &str, &str, Value)],
) -> Result<Vec<String>, String> {
    let mut passed = Vec::new();
    for (fault, pointer, key, new) in cases {
        if file
            .complaints(&with(base, pointer, key, Some(new.clone())))?
            .is_empty()
        {
            passed.push((*fault).to_owned());
        }
    }
    Ok(passed)
}

/// Returns each case's value that its schema refused: `base` with that one right value planted at the key `key` of what `pointer` leads to, which should pass.
///
/// A case whose value cannot be planted fails the test, as [`with`] says.
fn refused(
    file: File,
    base: &Value,
    cases: &[(&str, &str, &str, Value)],
) -> Result<Vec<String>, String> {
    let mut refused = Vec::new();
    for (value_named, pointer, key, new) in cases {
        if !file
            .complaints(&with(base, pointer, key, Some(new.clone())))?
            .is_empty()
        {
            refused.push((*value_named).to_owned());
        }
    }
    Ok(refused)
}

/// Returns `value` without the key `key` of the object at `pointer`, or none where the object or the key is not there.
fn taken(mut value: Value, pointer: &str, key: &str) -> Option<Value> {
    value.pointer_mut(pointer)?.as_object_mut()?.remove(key)?;
    Some(value)
}

/// Returns each case's field whose leaving out its schema did not refuse: `base` without that one field, which should not pass.
///
/// A case whose field is not there to leave out is returned too, since nothing was refused.
fn left_out(file: File, base: &Value, cases: &[(&str, &str, &str)]) -> Result<Vec<String>, String> {
    let mut passed = Vec::new();
    for (field, pointer, key) in cases {
        match taken(base.clone(), pointer, key) {
            Some(value) if !file.complaints(&value)?.is_empty() => {}
            Some(_) => passed.push((*field).to_owned()),
            None => passed.push(format!("{field}, which is not there to leave out")),
        }
    }
    Ok(passed)
}
