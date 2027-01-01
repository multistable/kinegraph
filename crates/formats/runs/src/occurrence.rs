// SPDX-License-Identifier: Apache-2.0
//! What happened to a run, as the machine takes it in (machine §2): of the ten kinds of occurrence, five: its start, an attempt that settled, a timer whose time came, an emission that a firing's work made outside a turn, and a message that arrived. Each other comes with the step that takes it, and a start's caller comes with calls.
//!
//! An occurrence is written as an object whose member `occurrence` names its kind, beside what names it and what it carries. Its id is made from these (machine §2): the run's id for a start, the occurrence's kind and the key that it names for an attempt and a timer, and the word `arrival` and the id that its emitter or its sender gave for an emission and for a message. The runner keeps it with the instant at which it recorded it, so that applying the occurrences again gives the same state (machine §1).

use serde::de::{Error as _, IgnoredAny};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use access::Space;
use graphs::Name;

use crate::{
    ArrivalId, AttemptKey, Failure, Firing, Made, MessageFor, RunId, Sender, Settlement, TimerKey,
};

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

/// An emission that a firing's work made outside a turn, as the work of a mounted process makes every one of its own (machine §2, §5.4). The machine judges it by law 5.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Emitted {
    /// The emission's id, which its emitter gave.
    pub id: ArrivalId,
    /// The firing whose work emitted it.
    #[serde(flatten)]
    pub firing: Firing,
    /// The port that it was emitted on.
    pub port: Name,
    /// What was emitted.
    pub payload: Value,
}

/// A message that arrived for the run (machine §2, foundations §2.5). The machine gives it the first verdict that applies.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// The message's id, which its sender gave: an arrival's, of the one set that an emission's is of.
    pub id: ArrivalId,
    /// What the message is for.
    pub r#for: MessageFor,
    /// What the message carries.
    pub payload: Value,
    /// Who sent it.
    pub sender: Sender,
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
        /// How the attempt ended: its result or its failure, as a worker or the program of a mounted process gave it, a failure that the engine made, or nothing.
        settlement: Settled,
    },
    /// A timer's time came (machine §5.5).
    TimerFired {
        /// The timer's key, the key of the `set_timer` that set it.
        key: TimerKey,
    },
    /// A firing that stays open emitted, outside a turn (machine §5.4).
    Emitted(Emitted),
    /// A message arrived for the run (machine §5.8).
    Message(Message),
}

/// How an attempt ended, as `attempt_settled` carries it (machine §2): what a worker or the program of a mounted process gave, which the machine judges (machine §5.3, errors §4); a failure that the engine made, which it takes as it stands; or nothing, as the program of a mounted process that ended without a failure settles.
///
/// It is written as an object of exactly one member: `result` or `failure`, as a [`Settlement`] is; `made`, which holds the failure that the engine made; or `nothing`, which holds null. It is told apart by that one member, so it is not read past a second one, known or not.
#[derive(Clone, Debug, PartialEq)]
pub enum Settled {
    /// What a worker or the program of a mounted process gave.
    Given(Settlement),
    /// A failure that the engine made of the attempt (machine §2).
    Made(Made),
    /// The attempt at the work of a mounted process ended, and gave nothing: the program has no result to give, since all that it makes it emits (machine §2, §5.3).
    Nothing,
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
    /// Nothing, written as null.
    Nothing(#[serde(deserialize_with = "null")] ()),
}

/// Reads null, and nothing else: the unit that serde derives a reader of is read from an empty object too, where the value stands inside an occurrence.
fn null<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    match Option::<IgnoredAny>::deserialize(deserializer)? {
        None => Ok(()),
        Some(IgnoredAny) => Err(D::Error::custom("expected null")),
    }
}

impl Serialize for Settled {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Given(settlement) => settlement.serialize(serializer),
            Self::Made(made) => serializer.serialize_newtype_variant("Settled", 2, "made", made),
            Self::Nothing => serializer.serialize_newtype_variant("Settled", 3, "nothing", &()),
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
            WrittenSettled::Nothing(()) => Self::Nothing,
        })
    }
}
