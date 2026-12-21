// SPDX-License-Identifier: Apache-2.0
//! A failure: what an attempt settles with where its work did not succeed (errors §1, worker §3).
//!
//! A failure is an [`Error`], its type, its message and its details, with two keys more, which say whether another attempt could help and how long to wait for one. It is written flat, the error's keys beside the two. Which error types an attempt may fail with, and what details each states, is the kind's manifest's to say, and the engine's to judge (errors §4).

use std::time::Duration;

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Error;

/// An error, with whether another attempt could help.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Failure {
    /// The error: its type, its message and its details.
    #[serde(flatten)]
    pub error: Error,
    /// False where another attempt could not help.
    pub retryable: bool,
    /// How long to wait before another attempt, in seconds, where what failed said so.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        serialize_with = "in_seconds",
        deserialize_with = "from_seconds"
    )]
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

/// Reads a wait from its number of seconds, as [`in_seconds`] writes it, and refuses null, which errors §1 does not write, and a wait below 0 or too long for a wait to hold, about 584 billion years. A wait that is left out is none.
fn from_seconds<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Duration>, D::Error> {
    let seconds = f64::deserialize(deserializer)?;
    Duration::try_from_secs_f64(seconds)
        .map(Some)
        .map_err(|_| D::Error::custom("not a wait in seconds"))
}
