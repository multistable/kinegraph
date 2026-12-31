// SPDX-License-Identifier: Apache-2.0
//! What a step asks its runner for (machine §3): of the commands, the four that are here so far: an attempt at a firing's work, that a job still at work be told to stop, a timer, and the run's end. Each other comes with the step that asks for it.
//!
//! A command is written as an object whose member `command` names it, beside its key (machine §4) and what it carries. A runner carries a command out once for its key, however often it is asked.
//!
//! A command's reader is the one that serde derives: a whole-number member written with a zero fraction, such as an `attempt` of `2.0`, is refused, where types §2.6 would take it as the whole number, since only the machine writes a command, and it writes each whole number with no fraction.

use std::num::NonZeroU32;
use std::time::Duration;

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
    /// That a job still at work be told to stop: the firing whose work it is has closed (machine §5.4).
    Cancel {
        /// The job's key.
        key: JobKey,
    },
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

impl Attempt {
    /// Returns how long the attempt may take: its `timeout_seconds`, as a duration.
    ///
    /// # Examples
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use kinegraph_runs::Attempt;
    /// use serde_json::json;
    ///
    /// let of = |seconds: u32| -> Attempt {
    ///     let attempt = json!({
    ///         "key": "k", "job": "j", "attempt": 1, "node": "refund", "tag": "[]",
    ///         "kind": "shop.refund", "version": "1", "config": {}, "secrets": [],
    ///         "timeout_seconds": seconds, "not_before": "2026-12-24T09:00:00Z",
    ///     });
    ///     serde_json::from_value(attempt).unwrap()
    /// };
    /// assert_eq!(of(1).timeout(), Duration::from_secs(1));
    /// assert_eq!(of(u32::MAX).timeout(), Duration::from_secs(4_294_967_295));
    /// ```
    #[must_use]
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(u64::from(self.timeout_seconds.get()))
    }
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
