// SPDX-License-Identifier: Apache-2.0
//! A run's record (record §2): what a reader is shown of a run, one type for each part of it that this build writes. The run's own fields are one part, [`Run`], and each firing, each token and each message is a part of its own, [`Firing`], [`Token`] and [`Message`] (record §7); a firing holds its [`Attempt`]s, each naming the [`Worker`] that it was handed out to, where it was handed out to one, and the run what is [`Open`]. A [`Record`] is the whole of them with the record's number, as the machine works it out (record §1). [`Record::parts`] writes each part as the text that a store keeps of it, a [`PartText`], and [`Record::from_parts`] reads a record back from them; a [`RecordWrite`] is what a runner sends of its record at one write (record §7).
//!
//! Each member is named as the page names it, and a member that the page lets be absent is left out where it is, never written as null. A set of words or of cases is an enum of what this build writes, whose cases carry only their own members: a run's [`Status`], a firing's [`Phase`], who wrote the status ([`WrittenBy`]), and what is [`Open`]; the published file takes, beside this build's, a word or a case that a later build adds (versions §2). A reader of the published file reads past a member that a case does not hold, whether another case holds it or none does (API §1, §9). Each case of a [`Status`], a [`Phase`] and an [`Open`] is titled in the schema with the name of the definition that states its sum there, and its word: `Run` for a status and `Firing` for a phase, each of which the schema states among the members of its part, and `Open` for what is open, as `RunCompleted`, `FiringSkipped` and `OpenJob`, by which a model in another language names it.
//!
//! A run's [`Status`] and a firing's [`Phase`] hold every case that a state's hold (machine §7), so that a record can be written of whatever a state holds, and a run's status `pending` too, which a start writes before the run has a state (record §1, machine §1); so a `pending` run has no edition yet, which it takes at its first step (versions §2). [`WrittenBy`] and [`Open`] hold the cases that this build writes. Each other case is added with what first writes it: of a run's status, the endings that a runner writes (record §3), and so `runner` of who wrote it; and of what is open, a called run, an approval, a held firing and a process.

mod firing;
mod parts;

use std::num::NonZeroU64;

use schemars::{JsonSchema, Schema};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use graphs::{Digest, KindAndVersion, Name, WorkflowName};
use own_members::own_members_only;

use crate::{
    ArrivalId, Edition, Error, Instant, JobKey, Labels, MessageFor, MessageVerdict, RunId, Sender,
    StartKey, Tag, TimerKey, TimerName,
};

pub use firing::{Attempt, Firing, OutsideWork, Phase, Worker};
pub use parts::{Changing, NotARecord, Part, PartKind, PartText, RecordWrite};

/// A run's whole record, as the machine works it out (record §1, §2): its number, and each of its parts as it stands. What `read` answers is a `ReadReply`.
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
    /// Each message that arrived for the run while it was live (record §2.5), in the order in which the machine took them.
    pub messages: Vec<Message>,
}

impl Record {
    /// Returns the firing of `node` under `tag`, which its node and its tag name among the record's firings (record §2.2); none where the record holds none.
    #[must_use]
    pub fn firing(&self, node: &Name, tag: &Tag) -> Option<&Firing> {
        (self.firings.iter()).find(|firing| firing.node == *node && firing.tag == *tag)
    }
}

/// The run's own fields (record §2.1): one part of its record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(transform = edition_from_the_first_step)]
pub struct Run {
    /// The run's id.
    pub run: RunId,
    /// The workflow's name.
    pub workflow: WorkflowName,
    /// The digest of the revision that the run started from (deployments §1).
    pub revision: Digest,
    /// The edition that the run keeps, from its first step on (versions §2): left out while the run is `pending`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edition: Option<Edition>,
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
    /// The run's labels (starts §1), left out where it has none.
    #[serde(default, skip_serializing_if = "Labels::is_empty")]
    pub labels: Labels,
    /// The run's input.
    pub input: Value,
    /// The instant at which the run started.
    pub started_at: Instant,
    /// What the run waits for (record §2.6). A run that is live and whose `open` is empty is between two steps.
    pub open: Vec<Open>,
    /// The record's number at the write that last changed these fields.
    #[serde(deserialize_with = "number::read_whole")]
    pub changed: NonZeroU64,
}

impl Run {
    /// Returns whether the run waits for the job `job` (record §2.6): whether its `open` holds a job of that key.
    #[must_use]
    pub fn is_open(&self, job: &JobKey) -> bool {
        (self.open.iter()).any(|open| match open {
            Open::Job {
                node: _,
                tag: _,
                key,
                kind: _,
                handed_out: _,
            } => key == job,
            Open::Timer {
                node: _,
                tag: _,
                key: _,
                name: _,
                at: _,
            } => false,
        })
    }
}

/// Holds a run's edition to its status in the schema (record §2.1): each run that is not `pending` has one.
///
/// The status is flattened into the run's own fields, so the run's schema holds a `oneOf` of its cases, one for each status, told apart by the `const` of `status`. Each case but `pending`'s requires `edition`. That a `pending` run has none is held by its writer. A schema with no such `oneOf` is left as it is.
fn edition_from_the_first_step(schema: &mut Schema) {
    let Some(Value::Array(cases)) = schema.get_mut("oneOf") else {
        return;
    };
    for case in cases {
        let Value::Object(case) = case else {
            continue;
        };
        let status = (case.get("properties"))
            .and_then(|properties| properties.get("status"))
            .and_then(|status| status.get("const"));
        if status != Some(&Value::from("pending"))
            && let Some(Value::Array(required)) = case.get_mut("required")
        {
            required.push(Value::from("edition"));
        }
    }
}

/// Where a run stands (record §2.1, foundations §2.3): `pending` before its first step, `running`, or how it ended, with what its ending holds. It is written under the member `status`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum Status {
    /// The run's start is kept, and its first step is not made yet (record §1).
    #[schemars(title = "RunPending")]
    Pending,
    /// The run has started, and has not ended.
    #[schemars(title = "RunRunning")]
    Running,
    /// The run ended with its output worked out.
    #[schemars(title = "RunCompleted")]
    Completed {
        /// The run's output.
        output: Value,
        /// The instant at which the run ended.
        ended_at: Instant,
    },
    /// The run failed.
    #[schemars(title = "RunFailed")]
    Failed {
        /// Its error (errors §3.3).
        error: Error,
        /// The instant at which the run ended.
        ended_at: Instant,
    },
    /// The run was asked to stop, and stopped.
    #[schemars(title = "RunCancelled")]
    Cancelled {
        /// The instant at which the run ended.
        ended_at: Instant,
    },
}

impl Status {
    /// Returns whether the run has ended: `completed`, `failed` or `cancelled`, and not `pending` or `running`.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::record::Status;
    ///
    /// assert!(!Status::Running.has_ended());
    /// let ended_at = "2026-12-25T09:00:00Z".parse().unwrap();
    /// assert!(Status::Cancelled { ended_at }.has_ended());
    /// ```
    #[must_use]
    pub const fn has_ended(&self) -> bool {
        match self {
            Self::Pending | Self::Running => false,
            Self::Completed {
                output: _,
                ended_at: _,
            }
            | Self::Failed {
                error: _,
                ended_at: _,
            }
            | Self::Cancelled { ended_at: _ } => true,
        }
    }
}

/// Who wrote a run's status (record §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WrittenBy {
    /// The machine worked the status out.
    Machine,
}

/// What a run waits for (record §2.6, law 9): what it is, written under the member `open`, its firing, by `node` and `tag`, and its key (machine §4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "open", rename_all = "snake_case")]
#[schemars(transform = own_members_only)]
pub enum Open {
    /// A job: the work of a firing, done outside the machine.
    #[schemars(title = "OpenJob")]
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
    #[schemars(title = "OpenTimer")]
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
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Token {
    /// The token's id.
    pub id: TokenId,
    /// The node that emitted it.
    pub node: Name,
    /// The tag that it is under: that of the firing that emitted it or, of a message that a receive admitted, the tag that the token made.
    pub tag: Tag,
    /// The port that it was emitted on.
    pub port: Name,
    /// Its payload, whole.
    pub payload: Value,
    /// The instant at which the machine took it.
    pub at: Instant,
    /// The record's number at the write that added it.
    #[serde(deserialize_with = "number::read_whole")]
    pub changed: NonZeroU64,
}

/// A token's id, as machine §4 writes it: the canonical form of the JSON list of its parts. A token that a firing emitted has its firing's key and its port, and one that an arrival made the word `arrival` and the arrival's id. It is compared and sent back as it is written, and no part is read out of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(transparent)]
pub struct TokenId(pub String);

/// A message that arrived for the run while it was live, as a record holds it (record §2.5): one part of the record. It never changes, and the record holds every one, in the order in which the machine took them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Message {
    /// The message's id, which its sender gave. Several messages of a record may hold one id, since only one that is admitted takes it: one that was refused may be sent again under its id, and is then judged afresh.
    pub id: ArrivalId,
    /// What the message is for.
    pub r#for: MessageFor,
    /// Who sent it.
    pub sender: Sender,
    /// Its verdict, by the name that foundations §2.5 gives it.
    pub verdict: MessageVerdict,
    /// The instant at which the machine took it.
    pub at: Instant,
    /// Its payload, whole. It is left out where a receive admitted the message, whose payload is that of the token that the receive emitted.
    #[serde(
        default,
        deserialize_with = "crate::present",
        skip_serializing_if = "Option::is_none"
    )]
    pub payload: Option<Value>,
    /// The record's number at the write that added it.
    #[serde(deserialize_with = "number::read_whole")]
    pub changed: NonZeroU64,
}
