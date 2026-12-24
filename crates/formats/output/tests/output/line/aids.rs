// SPDX-License-Identifier: Apache-2.0
//! What the tests of the line and of `describe` share: the keys that a value writes, and the next action that describes the program.

use kinegraph_output::NextAction;
use serde::Serialize;
use serde_json::Value;

/// Returns the keys that `value` writes, in its order; none where it writes no object.
pub(crate) fn keys(value: &impl Serialize) -> Vec<String> {
    let Ok(Value::Object(keys)) = serde_json::to_value(value) else {
        return Vec::new();
    };
    keys.keys().cloned().collect()
}

/// Returns the next action that describes the program.
pub(crate) fn describe() -> NextAction {
    NextAction {
        command: "kinegraph describe".to_owned(),
        description: "Describe the program: its version, and every leaf of its tree.".to_owned(),
    }
}
