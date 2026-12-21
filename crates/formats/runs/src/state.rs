// SPDX-License-Identifier: Apache-2.0
//! A run's state (machine §7): one value, which the machine works out from the run's occurrences, and which a runner saves as a snapshot.
//!
//! These are the parts that the three occurrences here make: the run's edition and revision, its id, space and start, its trigger and input; every firing with its phase; the log of tokens; the ids that were taken; the jobs and the timers that are open; and the run's status. Each other part comes with the occurrence that makes it, and the run's caller with calls.
//!
//! A state is written as an object and read back as written. What it holds by a key is written as a list, in the order of the keys' texts, and a list out of that order, or that names a key twice, is refused, so that a state has one written form. A firing's key is made of its node and its tag (machine §4), and the order of firings is by node, then by tag, which is the order of their keys' texts.

mod lists;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use access::Space;
use graphs::{Digest, Name};

use crate::{
    AttemptKey, Edition, Error, Instant, JobKey, Phase, RunId, SecretRead, Status, Tag, TimerKey,
};

/// A run's state, of the parts that the three occurrences here make (machine §7).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    #[serde(
        serialize_with = "lists::write_set",
        deserialize_with = "lists::read_set"
    )]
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
    /// The firing waits for its work to start.
    Pending,
    /// Its work has started, and has not settled.
    Running,
    /// Its work succeeded.
    Succeeded {
        /// The ports that it made active.
        #[serde(
            serialize_with = "lists::write_set",
            deserialize_with = "lists::read_set"
        )]
        active: BTreeSet<Name>,
    },
    /// It failed.
    Failed {
        /// Its error.
        error: Error,
    },
    /// It did no work, and no in-edge failed.
    Skipped,
    /// It did no work, since an in-edge failed.
    UpstreamFailed,
    /// It was stopped before it settled.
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
            Self::Succeeded { active: _ } => Phase::Succeeded,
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

/// A token's id (machine §4), by what made the token: of the cases, the one that is here so far. Each other comes with what makes it: an arrival, a map's item and a turn's emission.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenId {
    /// A firing emitted the token, once on its port, so its id is the firing's key and the port: the token's own node, tag and port.
    Firing,
}

/// An id that was taken (machine §2): an occurrence's kind with the key that names it, of the occurrences here whose id a key names. A start's id is the run's id, which the state holds. It is written as an object whose member `occurrence` names the kind, as the occurrence is; the cases stand in the order of their kinds' names, so that ids are ordered as their texts are.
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

/// A timer that is open: what it is for, by its name, and the firing that set it (machine §4, §7).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenTimer {
    /// What the timer is for.
    pub name: TimerName,
    /// The firing that set it.
    #[serde(flatten)]
    pub firing: Firing,
}

/// A timer's name, which says what it is for (machine §4): of the machine's own, the one that is here so far. Each other comes with what sets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerName {
    /// A wait node's timer (machine §5.5).
    Wait,
}
