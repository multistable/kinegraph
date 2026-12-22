// SPDX-License-Identifier: Apache-2.0
//! A run's record (record §2): what a reader is shown of a run, one type for each part of it that this build writes. The run's own fields are one part, [`Run`], and each firing and each token is a part of its own, [`Firing`] and [`Token`] (record §7); a firing holds its [`Attempt`]s, and the run what is [`Open`].
//!
//! Each member is named as the page names it, and a member that the page lets be absent is left out where it is, never written as null. A closed set is an enum whose cases carry only their own members: a run's [`Status`], a firing's [`Phase`], who wrote the status ([`WrittenBy`]), and what is open. So the members that a status or a phase holds, such as a failed run's `error` and the instant at which it ended, are written after `status` or `phase`, and each other member in the page's order.

mod firing;

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use graphs::{Digest, KindAndVersion, Name, WorkflowName};

use crate::{Edition, Error, Instant, JobKey, RunId, Tag, TimerKey, TimerName};

pub use firing::{Attempt, Firing, Phase, Work};

/// The run's own fields (record §2.1): one part of its record.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Run {
    /// The run's id.
    pub run: RunId,
    /// The workflow's name.
    pub workflow: WorkflowName,
    /// The digest of the revision that the run started from (deployments §1).
    pub revision: Digest,
    /// The edition that the run keeps, from its first step on (versions §2).
    pub edition: Edition,
    /// Where the run stands, with what its ending holds.
    #[serde(flatten)]
    pub status: Status,
    /// Who wrote the status (record §3).
    pub written_by: WrittenBy,
    /// The id of the trigger that the run started from.
    pub trigger: Name,
    /// The name of the principal that started the run, for a start by name. It is left out of a run that a request at the door, a provider's event or a call started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_by: Option<String>,
    /// The start's key (starts §3), left out where the start had none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1))]
    pub key: Option<String>,
    /// The run's labels: an object of names with their texts (starts §1).
    pub labels: BTreeMap<String, String>,
    /// The run's input.
    pub input: Value,
    /// The instant at which the run started.
    pub started_at: Instant,
    /// What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps.
    pub open: Vec<Open>,
    /// The record's number: how many writes have changed it, from 1 (record §1).
    pub number: NonZeroU64,
}

/// Where a run stands (record §2.1, foundations §2.3): `pending`, `running`, or how it ended, with what its ending holds. It is written under the member `status`. Of the statuses, these are the five that the machine works out; `terminated` and `timed_out` come with the runner that writes them (record §3).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Status {
    /// The run has not started: its start is written, and no step has been made.
    Pending,
    /// The run has started, and has not ended.
    Running,
    /// The run ended with its output worked out.
    Completed {
        /// The run's output.
        output: Value,
        /// The instant at which the run ended.
        ended_at: Instant,
    },
    /// The run failed.
    Failed {
        /// Its error (errors §3.3).
        error: Error,
        /// The instant at which the run ended.
        ended_at: Instant,
    },
    /// The run was asked to stop, and stopped.
    Cancelled {
        /// The instant at which the run ended.
        ended_at: Instant,
    },
}

/// Who wrote a run's status (record §3): of the two, the one that this build writes. `runner`, which writes the endings from outside the machine, comes with the runner that writes them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WrittenBy {
    /// The machine worked the status out.
    Machine,
}

/// What a run waits for (record §2.6, law 9), by its kind, with its firing and its key (machine §4). It is written under the member `kind`. Of the kinds, these are the two that this build opens; each other comes with what opens it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Open {
    /// A job: the work of a firing, done outside the machine.
    Job {
        /// The node of the job's firing.
        node: Name,
        /// The tag of the job's firing.
        tag: Tag,
        /// The job's key.
        key: JobKey,
        /// The kind and the version of the node.
        node_kind: KindAndVersion,
        /// Whether an attempt at the job is handed out (worker §4).
        handed_out: bool,
    },
    /// A timer that a firing set.
    Timer {
        /// The node of the firing that set the timer.
        node: Name,
        /// The tag of the firing that set the timer.
        tag: Tag,
        /// The timer's key.
        key: TimerKey,
        /// The timer's name, which says what it is for.
        name: TimerName,
        /// The instant at which the timer is due.
        at: Instant,
    },
}

/// A token, as a record holds it (record §2.4): one part of the record. A token never changes (law 3), and the record holds every token of the run, in the order in which the machine took them.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Token {
    /// The token's id.
    pub id: TokenId,
    /// The node of the firing that emitted it.
    pub node: Name,
    /// The tag of the firing that emitted it.
    pub tag: Tag,
    /// The port that it was emitted on.
    pub port: Name,
    /// Its payload, whole.
    pub payload: Value,
    /// The instant at which the machine took it.
    pub at: Instant,
    /// The record's number at the write that added it.
    pub changed: NonZeroU64,
}

/// A token's id, as machine §4 writes it: the canonical form of the JSON list of its parts. A token that a firing emitted has its firing's key and its port. It is compared and sent back as it is written, and no part is read out of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(transparent)]
pub struct TokenId(pub String);
