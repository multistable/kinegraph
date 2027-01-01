// SPDX-License-Identifier: Apache-2.0
//! What a run's program hears of the programs of its mounted processes, by the two signals that each sends it (Temporal runner §6): an emission of its work, and that its work ended. Temporal's library hands a program each signal of a task before the end of a timer or of an activity of that task (Temporal runner §3), and the program keeps each as it is handed it, in that order, and reads it as it takes it.
//!
//! A signal is what the program of a mounted process sends, so it is read as a server reads what a worker sends (API §1): its one value is an object with the members that Temporal runner §6 names and no other, and the failure in it is one that a `settle` could hold (worker §3). One that is not so cannot be read, and changes nothing, but for a `kinegraph.ended` whose job can be read: that is the program's last word, after which nothing more comes of it, so whatever else it holds its attempt settles, as the engine's `failure.violated` where the rest is not in its form (errors §3.1), and the run does not wait for the deadline of a program that has ended.

use graphs::Name;
use runs::{ArrivalId, Found, JobKey, Pointer, Settle, Settled, Violation, duration_of};
use serde_json::{Map, Value, json};
use temporalio_common::data_converters::RawValue;

use crate::crossing::read;
use crate::outcomes::{OfAnother, failure_unread};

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
    /// The job's work ended: its one attempt settles with nothing, with the failure that the program gave, or with the one that the engine makes of a word that is not in its form.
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

    /// Returns the key of the job that the signal names and what it says of it, or none where it cannot be read: where it is no object, or its `job` is no text, or where it is an emission of which a part cannot be read or that holds a member more, since the process that it is of may close by another.
    pub(super) fn read(&self) -> Option<(JobKey, Said)> {
        let (Self::Emission(given) | Self::Ended(given)) = self;
        let Value::Object(mut members) = read(given).ok()? else {
            return None;
        };
        let job = JobKey(text(&mut members, "job")?);
        let said = match self {
            Self::Emission(_) => {
                let emission = Said::Emission {
                    id: ArrivalId(text(&mut members, "id")?),
                    port: Name(text(&mut members, "port")?),
                    payload: members.shift_remove("payload")?,
                };
                members.is_empty().then_some(emission)?
            }
            Self::Ended(_) => Said::Ended(ended(&job, members)),
        };
        Some((job, said))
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

/// Returns how the one attempt at `job` settles, whose work ended as `members` say, the members of its `kinegraph.ended` but `job`: with nothing where there is none, and with the failure where it is one; and else as the engine's `failure.violated`. A member that the signal does not take fails the attempt too, and is not read past: it may be what the program had to say of its end, so an end that holds one is not taken as one with nothing to say, nor its failure as all that it said.
fn ended(job: &JobKey, mut members: Map<String, Value>) -> Settled {
    let failure = members.shift_remove("failure");
    if !members.is_empty() {
        let why = "the signal that the work ended holds a member that it does not take";
        return violated(
            failure.as_ref(),
            "no member beside `job` and `failure`",
            why,
        );
    }
    let Some(failure) = failure else {
        return Settled::Nothing;
    };
    settled_with(job, &failure).unwrap_or_else(|| {
        let why = "it is not in the form of a failure";
        violated(Some(&failure), "a failure", why)
    })
}

/// Returns how an attempt settles whose work ended with `failure`, where there is one, for which `expected` was expected, as a message says `why`: as the engine's `failure.violated`, whose violation is of the whole failure, since the reader of a `settle` names no place in it. It keeps what can be read of what the failure said of another attempt, and allows none where nothing can.
fn violated(failure: Option<&Value>, expected: &str, why: &str) -> Settled {
    let member = |name: &str| failure.and_then(|failure| failure.get(name));
    let violation = Violation {
        at: Pointer::root(),
        expected: expected.to_owned(),
        found: failure.map_or(Found::Missing, Found::of),
    };
    let retryable = member("retryable").and_then(Value::as_bool);
    let wait = member("retry_after_seconds").and_then(Value::as_f64);
    let said = OfAnother {
        retryable: retryable.unwrap_or(false),
        wait: wait.and_then(duration_of),
    };
    failure_unread(why, &violation, said)
}

/// Returns how an attempt at `job` settles with `failure`, read as the failure of a `settle` is (worker §3), through that call's own reader; none where that call would refuse it.
fn settled_with(job: &JobKey, failure: &Value) -> Option<Settled> {
    let body = json!({"protocol": 1, "key": job.0, "attempt": 1, "failure": failure});
    let settle: Settle = serde_json::from_value(body).ok()?;
    Some(Settled::Given(settle.settlement))
}
