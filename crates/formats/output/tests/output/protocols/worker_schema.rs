// SPDX-License-Identifier: Apache-2.0
//! The published schema of the worker's calls, as the tables of its bodies and of its replies judge a value by it, and how they ask serde whether a reader reads one.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::schemas::complaints_of_at;

/// The published schema of the worker's calls.
pub(super) const WORKER: &str = "contracts/schemas/worker.v1.json";

/// Returns whether the definition `name` of the published schema, read alone beside the definitions that it names, takes `value`.
///
/// # Panics
///
/// Where the schema cannot be read, so that a schema that is not there is never taken for one that refuses.
pub(super) fn takes(name: &str, value: &Value) -> bool {
    let complaints = complaints_of_at(WORKER, name, value);
    assert!(complaints.is_ok(), "{complaints:?}");
    complaints == Ok(Vec::new())
}

/// Returns whether serde reads `value` as a `T`.
pub(super) fn reads<T: DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone()).is_ok()
}
