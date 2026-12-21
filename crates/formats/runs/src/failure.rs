// SPDX-License-Identifier: Apache-2.0
//! A failure: what an attempt settles with where its work did not succeed (errors §1, worker §3).
//!
//! A failure is an error, its type, its message and its details, with two keys more, which say whether another attempt could help and how long to wait for one. Which error types an attempt may fail with, and what details each states, is the kind's manifest's to say, and the engine's to judge (errors §4).

use std::time::Duration;

use schemars::JsonSchema;
use serde::{Serialize, Serializer};
use serde_json::{Map, Value};

use graphs::ErrorType;

/// An error, with whether another attempt could help.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Failure {
    /// The error type (errors §2).
    #[serde(rename = "type")]
    pub error_type: ErrorType,
    /// Text for a person. Nothing decides by it.
    pub message: String,
    /// An object with the keys that the error type states. An error whose type states none has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<Map<String, Value>>,
    /// False where another attempt could not help.
    pub retryable: bool,
    /// How long to wait before another attempt, in seconds, where what failed said so.
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "in_seconds")]
    #[schemars(with = "Option<f64>", range(min = 0))]
    pub retry_after_seconds: Option<Duration>,
}

/// Writes a wait as its number of seconds.
#[expect(
    clippy::ref_option,
    reason = "serde hands the writer of a field a reference to the field"
)]
fn in_seconds<S: Serializer>(wait: &Option<Duration>, serializer: S) -> Result<S::Ok, S::Error> {
    wait.map(|wait| wait.as_secs_f64()).serialize(serializer)
}
