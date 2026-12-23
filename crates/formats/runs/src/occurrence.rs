// SPDX-License-Identifier: Apache-2.0
//! What happened to a run, as the machine takes it in (machine §2): of the ten kinds of occurrence, the three that are here so far: its start, an attempt that settled, and a timer whose time came. Each other comes with the step that takes it, and a start's caller comes with calls.
//!
//! An occurrence is written as an object whose member `occurrence` names its kind, beside what names it and what it carries. Its id is made from these (machine §2): the run's id for a start, and the occurrence's kind and the key that it names for the other two. The runner keeps it with the instant at which it recorded it, so that applying the occurrences again gives the same state (machine §1).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use access::Space;
use graphs::Name;

use crate::{AttemptKey, Failure, Made, RunId, Settlement, TimerKey};

/// A run's start: what its first occurrence holds (machine §5.1). It holds no caller yet: a run that a call started, and the caller that the start then carries (machine §2), come with calls.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Started {
    /// The run's id, which is the occurrence's id.
    pub run: RunId,
    /// The trigger that the run started from: its node's id.
    pub trigger: Name,
    /// The event, which the trigger emits on `main`.
    pub event: Value,
    /// The run's input.
    pub input: Value,
    /// The run's space.
    pub space: Space,
}

/// One thing that happened to a run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "occurrence", rename_all = "snake_case")]
pub enum Occurrence {
    /// The run started (machine §5.1).
    Started(Started),
    /// An attempt at a firing's work ended (machine §5.3).
    AttemptSettled {
        /// The attempt's key, the key of the `run` that asked for the attempt.
        key: AttemptKey,
        /// How the attempt ended: its result or its failure, as a worker or the program of a mounted process gave it, or a failure that the engine made.
        settlement: Settled,
    },
    /// A timer's time came (machine §5.5).
    TimerFired {
        /// The timer's key, the key of the `set_timer` that set it.
        key: TimerKey,
    },
}

/// How an attempt ended, as `attempt_settled` carries it (machine §2): what a worker or the program of a mounted process gave, which the machine judges (machine §5.3, errors §4), or a failure that the engine made, which it takes as it stands.
///
/// It is written as an object of exactly one member: `result` or `failure`, as a [`Settlement`] is, or `made`, which holds the failure that the engine made. It is told apart by that one member, so it is not read past a second one, known or not.
#[derive(Clone, Debug, PartialEq)]
pub enum Settled {
    /// What a worker or the program of a mounted process gave.
    Given(Settlement),
    /// A failure that the engine made of the attempt (machine §2).
    Made(Made),
}

/// A settlement as it is written: one member, which names what it holds.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum WrittenSettled {
    /// A result that was given.
    Result(Value),
    /// A failure that was given.
    Failure(Failure),
    /// A failure that the engine made.
    Made(Made),
}

impl Serialize for Settled {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Given(settlement) => settlement.serialize(serializer),
            Self::Made(made) => serializer.serialize_newtype_variant("Settled", 2, "made", made),
        }
    }
}

impl<'de> Deserialize<'de> for Settled {
    /// Reads a settlement through the form that it is written in.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match WrittenSettled::deserialize(deserializer)? {
            WrittenSettled::Result(result) => Self::Given(Settlement::Result(result)),
            WrittenSettled::Failure(failure) => Self::Given(Settlement::Failure(failure)),
            WrittenSettled::Made(made) => Self::Made(made),
        })
    }
}
