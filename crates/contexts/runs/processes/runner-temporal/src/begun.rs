// SPDX-License-Identifier: Apache-2.0
//! What a run's program goes on from (Temporal runner §2): its written start as the server's reading answers it, which crosses Temporal as one object.

use graphs::Digest;
use machine::Seen;
use runs::record::Record;
use runs::{Instant, Started};
use serde_json::{Value, json};

/// What a run's program goes on from, as the reading of its written start answers: the start, the instant at which it was taken, the revision's digest, and what the runner saw of it, which its record holds (record §1).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Begun {
    /// The start that it was judged to.
    pub(crate) started: Started,
    /// The instant at which the start was taken.
    pub(crate) at: Instant,
    /// The revision's digest.
    pub(crate) revision: Digest,
    /// What the runner saw of the start.
    pub(crate) seen: Seen,
}

impl Begun {
    /// Returns what the program goes on from, of the start `started` taken at `at` of the revision `revision`, whose record is `record`.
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
