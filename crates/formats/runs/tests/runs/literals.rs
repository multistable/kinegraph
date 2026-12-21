// SPDX-License-Identifier: Apache-2.0
//! What the tests' literals share: the keys that the occurrences and the commands name, and the reader that reads a literal back.

use serde::de::DeserializeOwned;
use serde_json::Value;

/// The key of the job that the literals name: the work of `refund`'s firing under the root tag.
pub(crate) const JOB: &str = r#"["run-1",["refund",[]]]"#;

/// The key of the first attempt at the job that the literals name.
pub(crate) const ATTEMPT: &str = r#"[["run-1",["refund",[]]],1]"#;

/// The key of the first timer `wait` of the firing of `pause` under the root tag.
pub(crate) const TIMER: &str = r#"["run-1",["pause",[]],"wait",1]"#;

/// The key of the end of the run that the literals name.
pub(crate) const FINISH: &str = r#"["run-1","finish"]"#;

/// Returns `value` read as `T`, or none where it is refused.
pub(crate) fn read<T: DeserializeOwned>(value: &Value) -> Option<T> {
    serde_json::from_value(value.clone()).ok()
}
