// SPDX-License-Identifier: Apache-2.0
//! A text that the caller gave, as a line carries it: no longer than its first 128 characters, and followed by `…` where it was cut, in `command`, in `args` and in the details of the program's own reasons (command line §10 item 3).

use std::path::Path;

use serde_json::{Map, Value};

/// How many characters of a text that the caller gave a line carries.
const CARRIED: usize = 128;

/// Returns `text`, a text that the caller gave, as a line carries it: whole where it is no longer than 128 characters, and otherwise its first 128, followed by `…`.
#[must_use]
pub fn cut(text: &str) -> String {
    if text.chars().count() <= CARRIED {
        text.to_owned()
    } else {
        text.chars().take(CARRIED).chain(['…']).collect()
    }
}

/// Returns `path`, a path that the caller gave or that the system resolved from one, as a line carries it: its text, cut as [`cut`] cuts a text that the caller gave.
#[must_use]
pub fn cut_path(path: &Path) -> String {
    cut(&path.to_string_lossy())
}

/// Returns `args`, a leaf's arguments by name, as a line carries them: each text, a value or one within a list or an object, no longer than its first 128 characters and followed by `…` where it was cut, and every other value as it is.
#[must_use]
pub fn carried(args: &Map<String, Value>) -> Map<String, Value> {
    (args.iter())
        .map(|(name, value)| (name.clone(), carried_value(value)))
        .collect()
}

/// Returns `value` as a line carries it: a text cut, each item of a list and each member of an object carried, and every other value as it is.
fn carried_value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(cut(text)),
        Value::Array(items) => Value::Array(items.iter().map(carried_value).collect()),
        Value::Object(members) => Value::Object(carried(members)),
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
    }
}
