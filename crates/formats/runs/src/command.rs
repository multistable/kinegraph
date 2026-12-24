// SPDX-License-Identifier: Apache-2.0
//! What a step asks its runner for (machine §3): of the commands, the three that are here so far: an attempt at a firing's work, a timer, and the run's end. Each other comes with the step that asks for it.
//!
//! A command is written as an object whose member `command` names it, beside its key (machine §4) and what it carries. A runner carries a command out once for its key, however often it is asked.
//!
//! A command is read only where its value is one that this build writes, as a state is, since a runner carries out what a step of this build asked for; so a whole-number member written with a zero fraction, such as an `attempt` of `2.0`, is refused, as serde derives its reader, where types §2.6 would take it as the whole number.

use std::num::NonZeroU32;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use graphs::{KindName, KindVersion, Name};

use crate::{AttemptKey, Error, FinishKey, Instant, JobKey, SecretRead, Tag, TimerKey};

/// One thing that a step asks its runner for.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    /// One attempt at a firing's work.
    Run(Attempt),
    /// A timer, which ends at an instant.
    SetTimer {
        /// The timer's key.
        key: TimerKey,
        /// The instant at which the timer ends.
        at: Instant,
    },
    /// The end of the run.
    Finish {
        /// The key of the run's end.
        key: FinishKey,
        /// How the run ended.
        ended: Ended,
    },
}

/// One attempt at a firing's work, as the machine asks a runner for it (machine §3): what the runner hands a worker (worker §2), and when it may.
///
/// It carries the attempt's number and the firing, its node and its tag, since a runner hands the worker both and reads no part out of a key.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Attempt {
    /// The attempt's key, which is the command's.
    pub key: AttemptKey,
    /// The job's key, the same for every attempt at the job.
    pub job: JobKey,
    /// The attempt's number, from 1.
    pub attempt: NonZeroU32,
    /// The firing's node.
    pub node: Name,
    /// The firing's tag.
    pub tag: Tag,
    /// The kind whose code is asked for.
    pub kind: KindName,
    /// The kind's version.
    pub version: KindVersion,
    /// What the work is given: the node's configuration, as it was resolved when the firing started. Each position that a secret fills holds null.
    pub config: Map<String, Value>,
    /// Each read of a secret in the configuration, by its name and its position.
    pub secrets: Vec<SecretRead>,
    /// How long the attempt may take, in seconds.
    pub timeout_seconds: NonZeroU32,
    /// The instant before which the attempt must not start.
    pub not_before: Instant,
}

/// How a run ended, as `finish` says it: one of the three statuses that the machine ends a run with (foundations §2.3). A runner writes the others.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Ended {
    /// The run completed, with its output (document §6).
    Completed {
        /// The run's output.
        output: Value,
    },
    /// The run failed, with its error (errors §3.3).
    Failed {
        /// The run's error.
        error: Error,
    },
    /// The run was asked to stop, and stopped (machine §5.10).
    Cancelled,
}
