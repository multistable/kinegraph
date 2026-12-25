// SPDX-License-Identifier: Apache-2.0
//! `beat`: a worker's word that it still holds an attempt, and whether it is to go on (worker §3, §4).
//!
//! What `beat` answers, in the form that a server of `/v1` writes, is a [`BeatReply`], one of three verdicts, and a worker reads it through [`BeatReplyRead`]: a verdict that it does not know is read as that word, and the worker ends its work on it as it does for `stop` (worker §3).

use std::num::NonZeroU32;

use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use graphs::One;

use super::Word;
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
    pub attempt: NonZeroU32,
}

/// The body of `beat` as it is read, before a [`Beat`] is made of its members.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unchecked {
    protocol: One,
    key: JobKey,
    #[serde(deserialize_with = "number::read_whole")]
    attempt: NonZeroU32,
}

impl<'de> Deserialize<'de> for Beat {
    /// Reads a body from an object alone, with each member that the call takes in the form that its schema states and no other member, the attempt's number written whole or with a zero fraction (types §2.6).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let Unchecked {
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

/// What `beat` answers, in the form that a server of `/v1` writes: one of three verdicts. A worker reads it as [`BeatReplyRead`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct BeatReply {
    /// Whether the worker goes on with the attempt.
    pub verdict: BeatVerdict,
}

/// What `beat` answers.
#[derive(Clone, Debug, PartialEq, Eq, JsonSchema)]
#[schemars(rename = "BeatReply")]
pub struct BeatReplyRead {
    /// Whether the worker goes on with the attempt.
    pub verdict: Word<BeatVerdict>,
}

/// What `beat` answers as it is read, before a [`BeatReplyRead`] is made of its verdict.
#[derive(Deserialize)]
struct UncheckedReply {
    verdict: Word<BeatVerdict>,
}

impl<'de> Deserialize<'de> for BeatReplyRead {
    /// Reads a reply from an object alone, past a member that it does not know (API §9), with its verdict as a word of this build or a later one (versions §2).
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let UncheckedReply { verdict } = super::object(deserializer)?;
        Ok(Self { verdict })
    }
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
