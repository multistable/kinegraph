// SPDX-License-Identifier: Apache-2.0
//! A text that the caller gave, as a line carries it: no longer than its first 128 characters, and followed by `…` where it was cut, in `command`, in `args` and in the details of the program's own reasons (command line §10 item 3).
//!
//! A list in `args` holds its first items, as many as keep `args`, as the line writes it, within [`ARGS_BYTES`], and a list that was cut ends with the item `…`, which is within the bound too: where no item fits, the list holds the item `…` alone. The bytes are counted as the line writes them, each escape among them, after each text is cut. This holds for every leaf, whatever its list, so that a line which carries `args` keeps room for the rest of what it says (command line §10 item 4).

use std::path::Path;

use output::written_bytes;

use crate::fit::first_fitting;
use serde_json::{Map, Value};

/// How many characters of a text that the caller gave a line carries.
const CARRIED: usize = 128;

/// The most bytes that `args` takes, as the line writes it, where a list in it is cut to its first items (command line §10 item 3).
const ARGS_BYTES: usize = 1_024;

/// The item with which a list in `args` that was cut ends.
const CUT: &str = "…";

/// Returns `text`, a text that the caller gave, or one that a leaf gives in part so, as a line carries it: whole where it is no longer than 128 characters, and otherwise its first 128, followed by `…`.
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

/// Returns `args`, a leaf's arguments by name, as a line carries them: each text, a value or one within a list or an object, no longer than its first 128 characters and followed by `…` where it was cut, every other value as it is, and each list of `args`, in their order, cut to its first items where `args` would be past 1,024 bytes as the line writes it, ended by the item `…`.
#[must_use]
pub fn carried(args: &Map<String, Value>) -> Map<String, Value> {
    let mut carried = carried_members(args);
    let lists: Vec<String> = (carried.iter())
        .filter(|(_, value)| value.is_array())
        .map(|(name, _)| name.clone())
        .collect();
    for name in lists {
        if bytes(&carried) <= ARGS_BYTES {
            break;
        }
        let Some(Value::Array(items)) = carried.insert(name.clone(), Value::Array(Vec::new()))
        else {
            continue;
        };
        let marker = bytes_of(&Value::from(CUT));
        let room = ARGS_BYTES.saturating_sub(bytes(&carried));
        let kept = first_fitting(items.iter().map(bytes_of), room.saturating_sub(marker + 1));
        let cut = items.into_iter().take(kept).chain([Value::from(CUT)]);
        carried.insert(name, Value::Array(cut.collect()));
    }
    carried
}

/// Returns each member of `members` as a line carries it, by [`carried_value`].
fn carried_members(members: &Map<String, Value>) -> Map<String, Value> {
    (members.iter())
        .map(|(name, value)| (name.clone(), carried_value(value)))
        .collect()
}

/// Returns `value` as a line carries it: a text cut, each item of a list and each member of an object carried, and every other value as it is.
fn carried_value(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(cut(text)),
        Value::Array(items) => Value::Array(items.iter().map(carried_value).collect()),
        Value::Object(members) => Value::Object(carried_members(members)),
        Value::Null | Value::Bool(_) | Value::Number(_) => value.clone(),
    }
}

/// Returns how many bytes `args` takes as the line writes it, or the most that a `usize` holds where it cannot be written.
fn bytes(args: &Map<String, Value>) -> usize {
    written_bytes(args).unwrap_or(usize::MAX)
}

/// Returns how many bytes `value` takes as the line writes it, or the most that a `usize` holds where it cannot be written.
fn bytes_of(value: &Value) -> usize {
    written_bytes(value).unwrap_or(usize::MAX)
}
