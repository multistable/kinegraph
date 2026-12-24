// SPDX-License-Identifier: Apache-2.0
//! What the tests' literals share: the keys that the occurrences and the commands name, beside the job's, which the values of the worker's calls hold, the reader that reads a literal back, and what a value writes as JSON.

use serde::de::DeserializeOwned;
use serde_json::Value;

/// The key of the first attempt at the job that the literals name.
pub(crate) const ATTEMPT: &str = r#"[["run-1",["refund",[]]],1]"#;

/// The key of the first timer `wait` of the firing of `pause` under the root tag.
pub(crate) const TIMER: &str = r#"["run-1",["pause",[]],"wait",1]"#;

/// The key of the end of the run that the literals name.
pub(crate) const FINISH: &str = r#"["run-1","finish"]"#;

/// Returns what a value writes as JSON, or null where it cannot be written.
pub(crate) fn written<T: serde::Serialize>(value: &T) -> Value {
    serde_json::to_value(value).unwrap_or(Value::Null)
}

/// Returns `value` read as `T`, or none where it is refused.
pub(crate) fn read<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}
