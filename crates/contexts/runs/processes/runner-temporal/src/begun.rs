// SPDX-License-Identifier: Apache-2.0
//! What the reading of a run's start gives back to its program (Temporal runner §8), which crosses Temporal as one object.

use graphs::Digest;
use machine::Seen;
use runs::record::Record;
use runs::{Instant, Started};
use serde_json::{Value, json};

/// What the reading of a run's start gives back (Temporal runner §8): the `started` occurrence that the start wrote, the instant at which the start was taken, the digest of the run's revision, and what the runner saw of the start, which the run's record holds (record §1) and which each of the program's writes of the record carries. The labels among it are the record's as the record stands when the reading is made.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Begun {
    /// The start that it was judged to.
    pub(crate) started: Started,
    /// The instant at which the start was taken.
    pub(crate) at: Instant,
    /// The revision's digest.
    pub(crate) revision: Digest,
    /// What the runner saw of the start, which each write of the record carries: the workflow's name, the start's key, who started the run, and the labels that the record holds when the reading is made.
    pub(crate) seen: Seen,
}

impl Begun {
    /// Returns what the reading gives back of the start `started` taken at `at` of the revision `revision`, whose record is `record` as it stands when the reading is made.
    pub(crate) fn new(started: Started, at: Instant, revision: Digest, record: &Record) -> Self {
        let seen = Seen {
            workflow: record.run.workflow.clone(),
            key: record.run.key.clone(),
            started_by: record.run.started_by.clone(),
            labels: record.run.labels.clone(),
        };
        Self {
            started,
            at,
            revision,
            seen,
        }
    }

    /// Returns it as it crosses Temporal: `{"started", "at", "revision", "workflow", "key", "started_by", "labels"}`.
    pub(crate) fn written(&self) -> Value {
        json!({
            "started": self.started,
            "at": self.at,
            "revision": self.revision,
            "workflow": self.seen.workflow,
            "key": self.seen.key,
            "started_by": self.seen.started_by,
            "labels": self.seen.labels,
        })
    }

    /// Returns what `value` holds, as [`Begun::written`] writes it; none where it holds no such object.
    pub(crate) fn read(value: &Value) -> Option<Self> {
        let member = |name: &str| value.get(name).cloned().unwrap_or(Value::Null);
        Some(Self {
            started: serde_json::from_value(member("started")).ok()?,
            at: serde_json::from_value(member("at")).ok()?,
            revision: serde_json::from_value(member("revision")).ok()?,
            seen: Seen {
                workflow: serde_json::from_value(member("workflow")).ok()?,
                key: serde_json::from_value(member("key")).ok()?,
                started_by: serde_json::from_value(member("started_by")).ok()?,
                labels: serde_json::from_value(member("labels")).ok()?,
            },
        })
    }
}
