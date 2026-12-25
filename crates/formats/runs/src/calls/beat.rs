// SPDX-License-Identifier: Apache-2.0
//! `beat`: a worker's word that it still holds an attempt, and whether it is to go on (worker §3, §4).
//!
//! A verdict that is none of the three is refused where a reply is read: the protocol's version says which verdicts there are, and a later `/v1` adds none.

use std::num::NonZeroU32;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use graphs::One;

use crate::JobKey;

/// The body of `beat`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct Beat {
    /// The protocol's version, which is `1`.
    pub protocol: One,
    /// The job's key, as the worker was handed it.
    pub key: JobKey,
    /// The attempt's number, as the worker was handed it.
    #[schemars(range(max = u32::MAX))]
    pub attempt: NonZeroU32,
}

/// The body of `beat`, as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    protocol: One,
    key: JobKey,
    #[serde(deserialize_with = "number::read_whole")]
    attempt: NonZeroU32,
}

impl<'de> Deserialize<'de> for Beat {
    /// Reads a body from an object alone, with each member that the call takes in the form that its schema states and no other member, the attempt's number written whole or with a zero fraction (types §2.6).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Written {
            protocol,
            key,
            attempt,
        } = super::object(deserializer)?;
        Ok(Self {
            protocol,
            key,
            attempt,
        })
    }
}

/// What `beat` answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BeatReply {
    /// Whether the worker goes on with the attempt.
    pub verdict: BeatVerdict,
}

/// Whether a worker goes on with an attempt that it beats for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BeatVerdict {
    /// The attempt is the worker's still.
    GoOn,
    /// The attempt has ended: the worker ends the work as soon as it can, and settles nothing.
    Stop,
    /// The engine never handed the attempt out: the worker ends the work, and settles nothing.
    Unknown,
}
