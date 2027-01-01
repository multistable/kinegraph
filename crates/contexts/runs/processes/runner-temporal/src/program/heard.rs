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

/// Returns how the one attempt at `job` settles, whose work ended as `members` say, the members of its `kinegraph.ended` but `job`: with nothing where there is none, and with the failure where it is one; and else as the engine's `failure.violated`, which keeps what can be read of what the failure said of another attempt. A key that the signal does not take fails the attempt too, and is not read past: its value may be what the program had to say of its end, so an end that holds one is not taken as one with nothing to say, nor its failure as all that it said. The violation is then of the first such key, counted from the signal; that of a failure is of the whole of it, since the reader of a `settle` names no place in it.
fn ended(job: &JobKey, mut members: Map<String, Value>) -> Settled {
    let failure = members.shift_remove("failure");
    if let Some((name, value)) = members.iter().next() {
        let message = "The signal that the attempt's work ended holds a key that it does not take.";
        let violation = Violation {
            at: Pointer::root().key(name),
            expected: "no key of this name".to_owned(),
            found: Found::of(value),
        };
        return failure_unread(message, &violation, of_another(failure.as_ref()));
    }
    let Some(failure) = failure else {
        return Settled::Nothing;
    };
    settled_with(job, &failure).unwrap_or_else(|| {
        let message = "The attempt's failure cannot be read: it is not in the form of a failure.";
        let violation = Violation {
            at: Pointer::root(),
            expected: "a failure".to_owned(),
            found: Found::of(&failure),
        };
        failure_unread(message, &violation, of_another(Some(&failure)))
    })
}

/// Returns what can be read of what `failure` said of another attempt, where there is one: that none could help where it says nothing of it that can be read.
fn of_another(failure: Option<&Value>) -> OfAnother {
    let member = |name: &str| failure.and_then(|failure| failure.get(name));
    let retryable = member("retryable").and_then(Value::as_bool);
    let wait = member("retry_after_seconds").and_then(Value::as_f64);
    OfAnother {
        retryable: retryable.unwrap_or(false),
        wait: wait.and_then(duration_of),
    }
}

/// Returns how an attempt at `job` settles with `failure`, read as the failure of a `settle` is (worker §3), through that call's own reader; none where that call would refuse it.
fn settled_with(job: &JobKey, failure: &Value) -> Option<Settled> {
    let body = json!({"protocol": 1, "key": job.0, "attempt": 1, "failure": failure});
    let settle: Settle = serde_json::from_value(body).ok()?;
    Some(Settled::Given(settle.settlement))
}
