// SPDX-License-Identifier: Apache-2.0
//! What a run's program hears of the programs of its mounted processes, by the two signals that each sends it (Temporal runner §6): an emission of its work, and that its work ended. Temporal's library hands a program each signal of a task before the end of a timer or of an activity of that task (Temporal runner §3), and the program keeps each as it is handed it, in that order, and reads it as it takes it.
//!
//! A signal is what the program of a mounted process sends, so it is read as a server reads what a worker sends (API §1): its one value is an object with the members that Temporal runner §6 names and no other, and the failure in it is one that a `settle` could hold (worker §3).

use graphs::Name;
use runs::{ArrivalId, JobKey, Settle, Settled};
use serde_json::{Map, Value, json};
use temporalio_common::data_converters::RawValue;

use crate::crossing::read;

/// A signal that a run's program was handed, as Temporal handed it.
pub(super) enum Heard {
    /// `kinegraph.emission`: the program of a mounted process emitted.
    Emission(RawValue),
    /// `kinegraph.ended`: the program of a mounted process ended.
    Ended(RawValue),
}

/// What a signal says of the job that it names.
pub(super) enum Said {
    /// The job's work emitted.
    Emission {
        /// The emission's id, which its emitter gave.
        id: ArrivalId,
        /// The port that it was emitted on.
        port: Name,
        /// What was emitted.
        payload: Value,
    },
    /// The job's work ended: its one attempt settles with nothing, or with the failure that the program gave.
    Ended(Settled),
}

impl Heard {
    /// Returns the signal's name.
    pub(super) const fn name(&self) -> &'static str {
        match self {
            Self::Emission(_) => "kinegraph.emission",
            Self::Ended(_) => "kinegraph.ended",
        }
    }

    /// Returns the key of the job that the signal names and what it says of it, or none where it cannot be read.
    pub(super) fn read(&self) -> Option<(JobKey, Said)> {
        let (Self::Emission(given) | Self::Ended(given)) = self;
        let Value::Object(mut members) = read(given).ok()? else {
            return None;
        };
        let job = JobKey(text(&mut members, "job")?);
        let said = match self {
            Self::Emission(_) => Said::Emission {
                id: ArrivalId(text(&mut members, "id")?),
                port: Name(text(&mut members, "port")?),
                payload: members.shift_remove("payload")?,
            },
            Self::Ended(_) => Said::Ended(match members.shift_remove("failure") {
                Some(failure) => settled_with(&job, &failure)?,
                None => Settled::Nothing,
            }),
        };
        members.is_empty().then_some((job, said))
    }
}

/// Takes the member `name` out of `members` and returns its text, or none where there is none or it is no text.
fn text(members: &mut Map<String, Value>, name: &str) -> Option<String> {
    match members.shift_remove(name)? {
        Value::String(text) => Some(text),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            None
        }
    }
}

/// Returns how an attempt at `job` settles with `failure`, read as the failure of a `settle` is (worker §3), through that call's own reader; none where that call would refuse it.
fn settled_with(job: &JobKey, failure: &Value) -> Option<Settled> {
    let body = json!({"protocol": 1, "key": job.0, "attempt": 1, "failure": failure});
    let settle: Settle = serde_json::from_value(body).ok()?;
    Some(Settled::Given(settle.settlement))
}
