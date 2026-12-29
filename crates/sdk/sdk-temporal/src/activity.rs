// SPDX-License-Identifier: Apache-2.0
//! The activity of a worker for the Temporal runner: one attempt at a job of a kind that it carries, done (Temporal runner §5).
//!
//! An activity's one argument is the job as worker §2 writes it, without `deadline`, which is read from Temporal: the instant by which the attempt must end. The work is polled beside a heartbeat at each beat, and what it gives crosses as `crossing` writes it.
//!
//! A job that cannot be read is said at `error`, by the ids of Temporal's that name its attempt, and is given nothing back, with no heartbeat: the attempt ends as one that nobody settles ends (worker §4), and the worker goes on. The work is dropped, before the activity ends, by the first of three.
//!
//! - The worker's [`Stop`], which each attempt hears by itself, whatever Temporal's library delivers. Nothing is given back, as a worker that dies gives nothing back.
//! - The attempt's deadline, as a worker over HTTP drops it. The attempt is counted from the instant at which it starts here, for as long as Temporal gives it, so the clocks of the two machines are never laid beside each other, and the count ends no sooner than Temporal's own. Nothing is given back: Temporal ends the attempt by its own limit, which the runner settles.
//! - A cancel of Temporal's own, asked for or of an attempt that Temporal has already ended. It is answered as one, which settles nothing.

use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures_util::future::{Either, select};
use runs::{ENCODING, Instant, JSON_PLAIN, Job, named, read_json};
use serde_json::{Map, Value};
use temporalio_common::data_converters::RawValue;
use temporalio_sdk::activities::ActivityError;
use tokio::sync::watch;
use tokio::time::sleep;

use crate::crossing::crossed;
use crate::{NotInForm, Work};

/// The stop of a worker, heard by every attempt that it holds, whatever Temporal's library delivers.
#[derive(Clone, Default)]
pub(crate) struct Stop(Arc<watch::Sender<bool>>);

impl Stop {
    /// Stops the worker: every attempt that it holds hears it, and every one that starts after.
    pub(crate) fn stop(&self) {
        self.0.send_replace(true);
    }

    /// Ends once the worker is stopped.
    pub(crate) async fn heard(&self) {
        let mut stopped = self.0.subscribe();
        // The sender is held here, so the wait ends with the stop alone.
        let _ = stopped.wait_for(|stopped| *stopped).await;
    }
}

/// An attempt as Temporal hands it out: what names it, how long it has, whether it is cancelled, and where its heartbeats go.
pub(crate) trait Attempt: Sync {
    /// Returns the activity's id.
    fn activity(&self) -> &str;

    /// Returns the id of the program that asked for the activity, or none where none did.
    fn program(&self) -> Option<&str>;

    /// Returns the instant at which Temporal started the attempt, or none where it says none.
    fn started(&self) -> Option<SystemTime>;

    /// Returns the instant by which the attempt must end, or none where Temporal keeps none.
    fn deadline(&self) -> Option<SystemTime>;

    /// Ends once the attempt is cancelled, by Temporal or by the worker's stop.
    fn cancelled(&self) -> impl Future<Output = ()> + Send;

    /// Sends a heartbeat, with no detail.
    fn beat(&self) -> impl Future<Output = ()> + Send;
}

/// What an attempt first ends or comes to.
enum Next<B> {
    /// The worker is stopped.
    Stopped,
    /// Temporal cancels the attempt.
    Cancelled,
    /// The work is done, and gave this.
    Done(Result<B, NotInForm>),
    /// The attempt's deadline has come.
    Late,
    /// The time of a beat has passed.
    Beat,
}

/// Does the attempt `at`, whose arguments are `given`, by `work`, with a heartbeat at each `beat`, and returns what crosses of it. `stop` is the worker's.
///
/// # Errors
///
/// The failure that the work gave, as `crossing` writes it; that nothing is given back, of a job that cannot be read or is not in form, and of work that the worker's stop or the attempt's deadline ended; and a cancel of Temporal's own.
pub(crate) async fn attempted<W: Work>(
    work: &W,
    given: &RawValue,
    at: &impl Attempt,
    beat: Duration,
    stop: &Stop,
) -> Result<RawValue, ActivityError> {
    let (Some(job), Some(left)) = (job(given, at.deadline()), left(at)) else {
        return Err(unread(at));
    };
    let mut stopped = pin!(stop.heard());
    let mut cancelled = pin!(at.cancelled());
    let mut late = pin!(sleep(left));
    let mut working = work.attempt(&job);
    loop {
        // The stop and the cancel are polled first, so that work that ends as either comes gives nothing back; and the stop before the cancel, since Temporal's library cancels the attempt for the stop too.
        let ended = select(stopped.as_mut(), cancelled.as_mut());
        let paced = pin!(sleep(beat));
        let timed = select(late.as_mut(), paced);
        let next = match select(ended, select(&mut working, timed)).await {
            Either::Left((Either::Left(_), _)) => Next::Stopped,
            Either::Left((Either::Right(_), _)) => Next::Cancelled,
            Either::Right((Either::Left((body, _)), _)) => Next::Done(body),
            Either::Right((Either::Right((Either::Left(_), _)), _)) => Next::Late,
            Either::Right((Either::Right((Either::Right(_), _)), _)) => Next::Beat,
        };
        match next {
            Next::Stopped => return Err(dropped(&job, "the worker stopped")),
            Next::Cancelled => return Err(ActivityError::cancelled()),
            Next::Done(Ok(body)) => return crossed(body.as_ref()),
            Next::Done(Err(NotInForm)) => return Err(unread(at)),
            Next::Late => return Err(dropped(&job, "its deadline passed")),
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

/// Returns how long Temporal gives the attempt `at` from its start, or none where Temporal keeps no time for it.
fn left(at: &impl Attempt) -> Option<Duration> {
    Some((at.deadline()?.duration_since(at.started()?)).unwrap_or_default())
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

/// Says that the work of the attempt at `job` is dropped, for `why`, and returns that nothing is given back for it.
fn dropped(job: &Job, why: &str) -> ActivityError {
    log::warn!(
        "the work of the attempt at {} is cancelled: {why}, and the worker gives nothing back for the attempt",
        named(job)
    );
    ActivityError::WillCompleteAsync
}

#[cfg(test)]
mod tests;
