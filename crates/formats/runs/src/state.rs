// SPDX-License-Identifier: Apache-2.0
//! A run's state (machine §7): one value, which the machine works out from the run's occurrences, and which a runner saves as a snapshot. No reader is shown it: what a reader is shown of a run is its [`record`](crate::record), a reading of the state with what its runner saw beside it (record §1).
//!
//! This build holds what the five occurrences that it takes make of a state: the run's edition and revision, its id, space and start, its trigger and input; every firing with its phase; the log of tokens; the ids that were taken; the jobs and the timers that are open; the run's status; and of each receive how many messages it admitted, and each message's verdict. Every other member comes with the occurrence that makes it, and the run's caller with calls. Of a timer's names, `wait` is the one that this build sets; each other comes with what sets it.

mod exact;
mod lists;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Map, Value};

use access::Space;
use graphs::{Digest, Name};

use crate::{
    ArrivalId, AttemptKey, Edition, Error, Instant, JobKey, MessageVerdict, Phase, RunId,
    SecretRead, Status, Tag, TimerKey,
};

/// A run's state, of what the five occurrences that this build takes make (machine §7). It is read only where its value is one that this build writes.
///
/// A state is written as an object, and what it holds by a key as a list in the order of the keys: firings by node, then by tag, each by its text; taken ids by kind, then by key or by id; jobs and timers by the key's text; and what each receive admitted by the receive's name. A state is read only where its value is one that this build writes. An edition fixes how a state is written (versions §2), and a runner reads a snapshot to save the next one, so a member that the build does not know would be lost, and a list out of order would be saved in another order. The reader reads the value, reads the state from it, writes the state again, and refuses the value where the two differ, with the place of the first difference as a pointer and never a value. It judges the value, never the text: the order of an object's members, white space, how a text is spelled and how a number inside a payload is spelled are not judged, and of a member named twice the last is read; a whole-number member written with a fraction or an exponent is refused. What a state holds is read so within it; what it holds, read alone, is read as serde derives its reader, past a member that it does not know. Inside what is data, the input, a payload and a configuration, nothing can differ: a value is written as it was read.
///
/// That costs a state's reading one pass more over the value: it is read as a value, read from that value, and written again to be compared.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct State {
    /// The edition that the run keeps from its start (machine §1).
    pub edition: Edition,
    /// The digest of the revision that the run started from (deployments §1).
    pub revision: Digest,
    /// The run's id.
    pub run: RunId,
    /// The run's space.
    pub space: Space,
    /// The instant at which the run started: the `now` of its `started` (machine §1).
    pub started_at: Instant,
    /// The trigger that the run started from: its node's id.
    pub trigger: Name,
    /// The run's input.
    pub input: Value,
    /// Every firing, by its key, with its phase and what that phase holds.
    #[serde(
        serialize_with = "lists::write_firings",
        deserialize_with = "lists::read_firings"
    )]
    pub firings: BTreeMap<Firing, Reached>,
    /// The log of tokens, in the order in which they were taken. It only grows (law 3).
    pub tokens: Vec<Token>,
    /// Every id that was taken, so that a duplicate is known (machine §2).
    pub taken: BTreeSet<Taken>,
    /// Each job that is open, by its key.
    #[serde(
        serialize_with = "lists::write_keyed",
        deserialize_with = "lists::read_keyed"
    )]
    pub jobs: BTreeMap<JobKey, OpenJob>,
    /// Each timer that is open, by its key.
    #[serde(
        serialize_with = "lists::write_keyed",
        deserialize_with = "lists::read_keyed"
    )]
    pub timers: BTreeMap<TimerKey, OpenTimer>,
    /// The run's status.
    pub status: Status,
    /// How many messages each receive admitted, by the receive's name (foundations §2.5). A receive that admitted none is not in it, and a state of a run in which none did is written without it, as edition 1 writes a state that no message reached (versions §2).
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        serialize_with = "lists::write_admitted",
        deserialize_with = "lists::read_admitted"
    )]
    pub admitted: BTreeMap<Name, NonZeroU32>,
    /// Each message that the run took while it was live, with its verdict, in the order in which it took them. A state that no message reached is written without it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<JudgedMessage>,
}

/// A firing: a node's under one tag, by the two parts of its key (machine §4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Firing {
    /// The node's id.
    pub node: Name,
    /// The tag.
    pub tag: Tag,
}

/// The phase that a firing has reached, with what that phase holds: the ports that a firing that succeeded made active, and the error of one that failed (machine §7). It is written under the member `phase`, as [`Phase`] writes it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum Reached {
    /// [`Phase::Pending`].
    Pending,
    /// [`Phase::Running`].
    Running,
    /// Its work succeeded.
    Succeeded {
        /// The ports that it made active.
        ports: BTreeSet<Name>,
    },
    /// It failed.
    Failed {
        /// Its error.
        error: Error,
    },
    /// [`Phase::Skipped`].
    Skipped,
    /// [`Phase::UpstreamFailed`].
    UpstreamFailed,
    /// [`Phase::Cancelled`].
    Cancelled,
}

impl Reached {
    /// Returns the phase that the firing has reached, without what it holds.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::{Phase, Reached};
    ///
    /// assert_eq!(Reached::Running.phase(), Phase::Running);
    /// ```
    #[must_use]
    pub const fn phase(&self) -> Phase {
        match self {
            Self::Pending => Phase::Pending,
            Self::Running => Phase::Running,
            Self::Succeeded { ports: _ } => Phase::Succeeded,
            Self::Failed { error: _ } => Phase::Failed,
            Self::Skipped => Phase::Skipped,
            Self::UpstreamFailed => Phase::UpstreamFailed,
            Self::Cancelled => Phase::Cancelled,
        }
    }
}

/// A token in the log: what a node emitted on a port under a tag, and its payload (machine §7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Token {
    /// The token's id.
    pub id: TokenId,
    /// The node that emitted it.
    pub node: Name,
    /// The port that it was emitted on.
    pub port: Name,
    /// The tag that it is under.
    pub tag: Tag,
    /// The payload.
    pub payload: Value,
}

/// A message that the run took, with its verdict (machine §7). Several may have one id, since only one that is admitted takes it: one that was refused is judged afresh where it is sent again (foundations §2.5).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JudgedMessage {
    /// The message's id.
    pub id: ArrivalId,
    /// Its verdict.
    pub verdict: MessageVerdict,
}

/// A token's id (machine §4), by what made the token: of the cases, the two that are here so far. Each other comes with what makes it: a map's item and a turn's emission. A firing's is written as the text `firing`, and an arrival's as an object whose one member, `arrival`, holds the arrival's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenId {
    /// A firing emitted the token, once on its port, so its id is the firing's key and the port: the token's own node, tag and port.
    Firing,
    /// An arrival made the token: an emission of a firing's work, or a message that a receive admitted, so the token has the arrival's id.
    Arrival(ArrivalId),
}

/// An id that was taken (machine §2): an occurrence's kind with the key that names it, or, of an arrival, the word `arrival` with the id that its sender gave, one word for an emission's and a message's, since one set of ids serves both (foundations §2.5). A start's id is the run's id, which the state holds. It is written as an object whose member `occurrence` holds that kind or that word; the order of its cases is the order in which a state writes taken ids: by kind, then by key or by id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "occurrence", rename_all = "snake_case")]
pub enum Taken {
    /// An attempt that settled.
    AttemptSettled {
        /// The attempt's key.
        key: AttemptKey,
    },
    /// A timer that fired.
    TimerFired {
        /// The timer's key.
        key: TimerKey,
    },
    /// An arrival that was taken, and not refused: an emission that law 5 takes, or a message that a receive admitted.
    Arrival {
        /// The arrival's id.
        id: ArrivalId,
    },
}

/// A job that is open: its firing, the number of its newest attempt, and its firing's configuration (machine §7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OpenJob {
    /// The firing whose work the job is.
    #[serde(flatten)]
    pub firing: Firing,
    /// The number of the job's newest attempt, from 1.
    pub attempt: NonZeroU32,
    /// The firing's configuration, as it was resolved when the firing started. Each position that a secret fills holds null (law 17).
    pub config: Map<String, Value>,
    /// Each read of a secret in the configuration, by its name and its position.
    pub secrets: Vec<SecretRead>,
}

/// A timer that is open: what it is for, by its name, the firing that set it, the instant at which it was set and the instant that it is set to (machine §4, §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenTimer {
    /// What the timer is for.
    pub name: TimerName,
    /// The firing that set it.
    #[serde(flatten)]
    pub firing: Firing,
    /// The instant at which it was set: the `now` of the step that set it.
    pub set_at: Instant,
    /// The instant that it is set to, at which it ends: the `at` of the `set_timer` that set it.
    pub at: Instant,
}

/// A timer's name, which says what it is for (machine §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TimerName {
    /// A wait node's timer (machine §5.5).
    Wait,
}

impl Serialize for State {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, serializer)
    }
}

impl<'de> Deserialize<'de> for State {
    /// Reads a state only where its value is one that this build writes: the value is read, the state is read from it and written again, and the value is refused where the two differ.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let read = Value::deserialize(deserializer)?;
        let state = Self::deserialize(&read).map_err(D::Error::custom)?;
        let written = serde_json::to_value(&state).map_err(D::Error::custom)?;
        match exact::first_difference(&read, &written) {
            None => Ok(state),
            Some(at) => Err(D::Error::custom(format!(
                "a state that this build does not write so: it differs first at the pointer {}",
                Value::String(at.to_string())
            ))),
        }
    }
}
