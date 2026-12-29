// SPDX-License-Identifier: Apache-2.0
//! The activity of a worker for the Temporal runner: one attempt at a job of a kind that it carries, done (Temporal runner §5).
//!
//! An activity's one argument is the job as worker §2 writes it, without `deadline`, which is read from Temporal: the instant by which the attempt must end. The work is polled beside a heartbeat at each beat, and what it gives crosses as `crossing` writes it.
//!
//! A job that cannot be read is said at `error`, by the ids of Temporal's that name its attempt, and is given nothing back, with no heartbeat: the attempt ends as one that nobody settles ends (worker §4), and the worker goes on. Where Temporal cancels the activity, the work is dropped before the activity ends. Where the worker's stop is what cancelled it, nothing is given back, as a worker that dies gives nothing back; otherwise the cancel is Temporal's own, asked for or of an attempt that Temporal has already ended, and it is answered as one, which settles nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

use futures_util::future::{Either, select};
use runs::{Instant, JSON_PLAIN, Job, named, read_json};
use serde_json::{Map, Value};
use temporalio_common::data_converters::RawValue;
use temporalio_sdk::activities::ActivityError;

use crate::crossing::{ENCODING, crossed};
use crate::{NotInForm, Work};

/// An attempt as Temporal hands it out: what names it, how long it has, whether it is cancelled, and where its heartbeats go.
pub(crate) trait Attempt: Sync {
    /// Returns the activity's id.
    fn activity(&self) -> &str;

    /// Returns the id of the program that asked for the activity, or none where none did.
    fn program(&self) -> Option<&str>;

    /// Returns the instant by which the attempt must end, or none where Temporal keeps none.
    fn deadline(&self) -> Option<SystemTime>;

    /// Ends once the attempt is cancelled, by Temporal or by the worker's stop.
    fn cancelled(&self) -> impl Future<Output = ()> + Send;

    /// Sends a heartbeat, with no detail.
    fn beat(&self) -> impl Future<Output = ()> + Send;
}

/// What an attempt first ends or comes to: its cancel, the end of its work, or its next beat.
enum Next<B> {
    /// The attempt is cancelled.
    Cancelled,
    /// The work is done, and gave this.
    Done(Result<B, NotInForm>),
    /// The time of a beat has passed.
    Beat,
}

/// Does the attempt `at`, whose arguments are `given`, by `work`, with a heartbeat at each `beat`, and returns what crosses of it. `stopped` holds once the worker is stopped.
///
/// # Errors
///
/// The failure that the work gave, as `crossing` writes it; that nothing is given back, of a job that cannot be read or is not in form, and of an attempt that the worker's stop cancelled; and a cancel of Temporal's own.
pub(crate) async fn attempted<W: Work>(
    work: &W,
    given: &RawValue,
    at: &impl Attempt,
    beat: Duration,
    stopped: &AtomicBool,
) -> Result<RawValue, ActivityError> {
    let Some(job) = job(given, at.deadline()) else {
        return Err(unread(at));
    };
    let mut working = work.attempt(&job);
    loop {
        let paced = select(&mut working, Box::pin(tokio::time::sleep(beat)));
        // The cancel is polled first, so that work that ends as the attempt is cancelled gives nothing back.
        let next = match select(Box::pin(at.cancelled()), paced).await {
            Either::Left(((), _)) => Next::Cancelled,
            Either::Right((Either::Left((body, _)), _)) => Next::Done(body),
            Either::Right((Either::Right(((), _)), _)) => Next::Beat,
        };
        match next {
            Next::Cancelled => return Err(cancelled(&job, stopped)),
            Next::Done(Ok(body)) => return crossed(body.as_ref()),
            Next::Done(Err(NotInForm)) => return Err(unread(at)),
            Next::Beat => at.beat().await,
        }
    }
}

/// Returns the job that `given`, an activity's arguments, holds, with `deadline`, or none where there is not one argument, or it is not one JSON object in plain JSON, or Temporal keeps no time for the attempt, or the object is not a job of an effect.
fn job(given: &RawValue, deadline: Option<SystemTime>) -> Option<Job> {
    let [argument] = given.payloads.as_slice() else {
        return None;
    };
    if argument.metadata.get(ENCODING).map(Vec::as_slice) != Some(JSON_PLAIN) {
        return None;
    }
    let mut object: Map<String, Value> = read_json(&argument.data).ok()?;
    let deadline = Instant::of(deadline?).to_string();
    object.insert("deadline".to_owned(), Value::String(deadline));
    serde_json::from_value(Value::Object(object)).ok()
}

/// Says that the job of the attempt `at` cannot be read, and returns that nothing is given back for it.
fn unread(at: &impl Attempt) -> ActivityError {
    log::error!(
        "the job of the attempt at activity `{}`, program `{}` cannot be read: the worker gives nothing back for the attempt",
        at.activity(),
        at.program().unwrap_or("none")
    );
    ActivityError::WillCompleteAsync
}

/// Returns what an attempt at `job` that is cancelled ends with: that nothing is given back, once `stopped` holds, which is said, or the cancel, which is Temporal's own.
fn cancelled(job: &Job, stopped: &AtomicBool) -> ActivityError {
    if !stopped.load(Ordering::SeqCst) {
        return ActivityError::cancelled();
    }
    log::warn!(
        "the work of the attempt at {} is cancelled: the worker stopped, and gives nothing back for the attempt",
        named(job)
    );
    ActivityError::WillCompleteAsync
}

#[cfg(test)]
mod tests;
