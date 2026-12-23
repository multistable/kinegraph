// SPDX-License-Identifier: Apache-2.0
//! A run's record (record §2): what a reader is shown of a run, one type for each part of it that this build writes. The run's own fields are one part, [`Run`], and each firing and each token is a part of its own, [`Firing`] and [`Token`] (record §7); a firing holds its [`Attempt`]s, and the run what is [`Open`]. A [`Record`] is the whole of them with the record's number, as `read` writes one (API §7.1).
//!
//! Each member is named as the page names it, and a member that the page lets be absent is left out where it is, never written as null. A closed set is an enum whose cases carry only their own members: a run's [`Status`], a firing's [`Phase`], who wrote the status ([`WrittenBy`]), and what is [`Open`]. The schema of each case refuses a member that only another case holds.
//!
//! A run's [`Status`] and a firing's [`Phase`] hold every case that a state's hold (machine §7), so that a record can be written of whatever a state holds; [`WrittenBy`] and [`Open`] hold the cases that this build writes. Each other case is added with what first writes it: of a run's status, `pending`, which a start writes before the run has a state (machine §1), and the endings that a runner writes (record §3), and so `runner` of who wrote it; and of what is open, a called run, an approval, a held firing and a process.

mod firing;

use std::num::NonZeroU64;

use schemars::{JsonSchema, Schema};
use serde::Serialize;
use serde_json::{Map, Value};

use graphs::{Digest, KindAndVersion, Name, WorkflowName};

use crate::{Edition, Error, Instant, JobKey, RunId, StartKey, Tag, TimerKey, TimerName};

pub use firing::{Attempt, Firing, OutsideWork, Phase};

/// A run's whole record, as `read` writes one (API §7.1): its number (record §1), and each of its parts as it stands (record §7). Of the lists that `read` names, this build writes `firings` and `tokens`; each other comes with what first writes its parts.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct Record {
    /// The record's number: that of the last write that changed it (record §1).
    pub number: NonZeroU64,
    /// The run's own fields (record §2.1).
    pub run: Run,
    /// Each firing (record §2.2), by its node and then its tag.
    pub firings: Vec<Firing>,
    /// Each token (record §2.4), in the order in which the machine took them.
    pub tokens: Vec<Token>,
}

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
    /// The name of the principal that started the run, for a start by name (record §2.1): a principal's name, which is access's word, written as its text. It is left out of a run that a request at the door, a provider's event or a call started.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_by: Option<String>,
    /// The start's key (starts §3), left out where the start had none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<StartKey>,
    /// The run's input.
    pub input: Value,
    /// The instant at which the run started.
    pub started_at: Instant,
    /// What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps.
    pub open: Vec<Open>,
    /// The record's number at the write that last changed these fields.
    pub changed: NonZeroU64,
}

/// Where a run stands (record §2.1, foundations §2.3): `running`, or how it ended, with what its ending holds. It is written under the member `status`.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum Status {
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

/// Who wrote a run's status (record §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WrittenBy {
    /// The machine worked the status out.
    Machine,
}

/// What a run waits for (record §2.6, law 9): what it is, written under the member `open`, its firing, by `node` and `tag`, and its key (machine §4).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "open", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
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
        kind: KindAndVersion,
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

/// Makes the schema of each case of a closed set refuse a member that only another case holds, so that the run's `"status": "running"` with an `ended_at` does not pass. A member that no case holds is still read past (API §1).
///
/// It does so for any closed set whose schema is a `oneOf` of its cases, as an enum written under a tag has, and leaves any other schema as it is; so a closed set of another crate of the published language takes it as its schema's transform too.
pub fn own_members_only(schema: &mut Schema) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    let members = |case: &Value| -> Vec<String> {
        (case.get("properties").and_then(Value::as_object))
            .map_or_default(|properties| properties.keys().cloned().collect())
    };
    let every: Vec<Vec<String>> = cases.iter().map(members).collect();
    for (own, case) in every.iter().zip(cases.iter_mut()) {
        let Some(case) = case.as_object_mut() else {
            continue;
        };
        let properties = case
            .entry("properties")
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(properties) = properties.as_object_mut() else {
            continue;
        };
        for member in every.iter().flatten() {
            if !own.contains(member) {
                properties.insert(member.clone(), Value::Bool(false));
            }
        }
    }
}
