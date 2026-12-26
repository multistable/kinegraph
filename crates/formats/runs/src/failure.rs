// SPDX-License-Identifier: Apache-2.0
//! A failure: what an attempt settles with where its work did not succeed (errors §1, worker §3).
//!
//! A failure is an [`Error`], its type, its message and its details, with two keys more, which say whether another attempt could help and how long to wait for one. It is written flat, the error's keys beside the two. Which error types an attempt may fail with, and what details each states, is the kind's manifest's to say, and the engine's to judge (errors §4).
//!
//! The wait is a number of seconds from 0 to 2^53 − 1, the most of a published number not held in 32 bits (types §2.6), and every such number that a double holds is a wait: the engine holds it as [`duration_of`] gives it, and where the instant before which the next attempt must not start would be past the last instant, it is the last.

mod made;

use std::time::Duration;

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::{Error, duration_of};

pub use made::{LOST_AFTER, LimitFailure, Made, NotMade};

/// The most that a failure's wait before another attempt, its `retry_after_seconds`, may be: 2^53 − 1 seconds, the most of a published number not held in 32 bits (types §2.6), [`number::MOST_AGREED`]. A wait past it is refused where it is read.
pub const MOST_RETRY_AFTER: Duration = Duration::from_secs(number::MOST_AGREED);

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

/// Reads a wait from its number of seconds, as [`in_seconds`] writes it, by [`duration_of`], so that the longest wait, of 2^53 − 1 seconds, is read back as itself. It refuses null, which errors §1 does not write, a wait below 0, and one past the most, [`MOST_RETRY_AFTER`] (types §2.6). What it is handed is the double that JSON's reader took the numeral to, the nearest one: a numeral that rounds past the largest double, such as `1e309`, is refused by that reader before it reaches this, and one that rounds past the most, such as `9007199254740991.6`, which rounds to 2^53, here; and one below 0 that rounds to 0, such as `-1e-400`, is a wait of no time. A wait that is left out is none.
pub(crate) fn from_seconds<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Duration>, D::Error> {
    let seconds = f64::deserialize(deserializer)?;
    (duration_of(seconds).filter(|wait| *wait <= MOST_RETRY_AFTER))
        .map(Some)
        .ok_or_else(|| D::Error::custom("not a wait in seconds"))
}
