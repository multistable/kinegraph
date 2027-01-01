// SPDX-License-Identifier: Apache-2.0
//! What a run's program asks Temporal for beside the programs of its mounted processes (Temporal runner §4, §5, §8): the activity of a job, after a timer where its attempt must not start before an instant, the record's write, and a timer; each with a cancellation of its own, which Temporal's request that the program be cancelled does not reach.

use std::sync::Arc;
use std::time::Duration;

use runs::record::RecordWrite;
use runs::{Attempt, Command, Instant, Occurrence, duration_of};
use serde_json::Value;
use temporalio_common::RetryPolicy;
use temporalio_common::UntypedActivity;
use temporalio_common::data_converters::RawValue;
use temporalio_sdk::{ActivityOptions, TimerOptions, WorkflowCancellationToken, WorkflowContext};

use super::Program;
use super::carried::{Arrived, Carried};
use crate::crossing::{raw, read};
use crate::ended::outcome_of;
use crate::server::{RECORD_WRITE, written};
use crate::untaken::Untaken;
use crate::{Activity, ActivityId, taken, trace_of_draw};

/// How long an activity of the server's own may run before Temporal tries it again: a reading of a start, with its graph's check, or a write of the record.
const SERVER_ACTIVITY: Duration = Duration::from_mins(1);

/// The first wait before Temporal tries an activity of the server's own again, which doubles at each try up to [`crate::TRIED_AGAIN`].
const FIRST_WAIT: Duration = Duration::from_secs(1);

impl Carried {
    /// Asks for `write`, a write of the record, by the record's write activity under `id`, which Temporal tries again until it is answered.
    pub(super) fn write(&mut self, write: &RecordWrite, id: &ActivityId) {
        let number = write.number;
        let argument = raw_of(&written(&self.space, &self.run, write));
        let options = server_options(id);
        let ctx = self.ctx.clone();
        self.writing = self.writing.saturating_add(1);
        self.open.push(Box::pin(async move {
            let writing =
                ctx.execute_activity(UntypedActivity::new(RECORD_WRITE), argument, options);
            let answer = writing.await.ok().and_then(|answer| read(&answer).ok());
            match answer.and_then(|answer| answer.get("kept")?.as_bool()) {
                Some(true) => Arrived::Written(number),
                Some(false) => Arrived::NotLive,
                None => Arrived::Untaken(Untaken::WriteUnread),
            }
        }));
    }

    /// Asks for the activity `activity` of `command`, a `run`, issued at `now`: after a timer until the instant before which its attempt must not start, where that is later than `now`.
    pub(super) fn job(&mut self, activity: &Activity, command: &Command, now: Instant) {
        let Command::Run(attempt) = command else {
            return;
        };
        let attempt: Attempt = attempt.clone();
        let argument = activity.argument(&trace(&self.ctx)).as_ref().map(raw_of);
        let options = ActivityOptions::with_start_to_close_timeout(activity.start_to_close())
            .cancellation_token(WorkflowCancellationToken::new())
            .activity_id(activity.id().as_str().to_owned())
            .task_queue(activity.queue().to_owned())
            .schedule_to_start_timeout(activity.schedule_to_start())
            .heartbeat_timeout(Activity::HEARTBEAT)
            .retry_policy(
                RetryPolicy::builder()
                    .maximum_attempts(Activity::MAXIMUM_ATTEMPTS)
                    .build(),
            )
            .build();
        let not_before = activity.not_before();
        let ctx = self.ctx.clone();
        let graph = Arc::clone(&self.graph);
        let type_name = activity.type_name();
        self.open.push(Box::pin(async move {
            if not_before > now {
                let wait = timer(until(not_before, now), &WorkflowCancellationToken::new());
                ctx.timer(wait).await;
            }
            let Some(argument) = argument else {
                return Arrived::Untaken(Untaken::JobUnwritten);
            };
            let ended = ctx.execute_activity(UntypedActivity::new(type_name), argument, options);
            let Some(outcome) = outcome_of(ended.await) else {
                return Arrived::Untaken(Untaken::EndUnread);
            };
            let settlement = match taken(&outcome) {
                runs::Settled::Given(given) => machine::settled(&graph, &attempt, given),
                other @ (runs::Settled::Made(_) | runs::Settled::Nothing) => other,
            };
            let key = attempt.key.clone();
            Arrived::Occurrence(Box::new(Occurrence::AttemptSettled { key, settlement }))
        }));
    }
}

/// Returns the options of a timer of `duration`, with `cancellation`, one of its own, which Temporal's request that the program be cancelled does not reach: such a request stays in the program's history, and the program goes on to its run's end.
pub(super) fn timer(duration: Duration, cancellation: &WorkflowCancellationToken) -> TimerOptions {
    TimerOptions::builder(duration)
        .cancellation_token(cancellation.clone())
        .build()
}

/// Returns how long a timer set at `now` waits until `at`: the time between them, to the millisecond above, and none where `at` is not after `now`, so that the timer ends at once: Temporal takes a timer of no length, and fires it at once.
pub(super) fn until(at: Instant, now: Instant) -> Duration {
    let seconds = at.seconds_since(now).as_f64().unwrap_or(0.0);
    let length = duration_of(seconds).unwrap_or(Duration::ZERO);
    let whole = Duration::from_millis(u64::try_from(length.as_millis()).unwrap_or(u64::MAX));
    if whole < length {
        whole.saturating_add(Duration::from_millis(1))
    } else {
        whole
    }
}

/// Returns a trace for one job, made of the program's own random numbers, which Temporal keeps in its history, as [`trace_of_draw`] writes them.
pub(super) fn trace(ctx: &WorkflowContext<Program>) -> String {
    trace_of_draw([ctx.random(), ctx.random(), ctx.random()])
}

/// Returns the options of an activity of the server's own under `id`: on the server's queue, which is the program's own, tried again until it is answered, at first after [`FIRST_WAIT`], and at most [`crate::TRIED_AGAIN`] apart, with a cancellation of its own, as a job's activity and a timer have, which Temporal's request that the program be cancelled does not reach.
pub(super) fn server_options(id: &ActivityId) -> ActivityOptions {
    ActivityOptions::with_start_to_close_timeout(SERVER_ACTIVITY)
        .cancellation_token(WorkflowCancellationToken::new())
        .activity_id(id.as_str().to_owned())
        .retry_policy(
            RetryPolicy::builder()
                .initial_interval(FIRST_WAIT)
                .backoff_coefficient(2.0)
                .maximum_interval(crate::TRIED_AGAIN)
                .maximum_attempts(0)
                .build(),
        )
        .build()
}

/// Returns `value` as Temporal takes it; `null` where it holds a number that no finite double holds, which no value that the runner writes holds.
pub(super) fn raw_of(value: &Value) -> RawValue {
    raw(value)
        .or_else(|_| raw(&Value::Null))
        .unwrap_or_else(|_| RawValue::new(Vec::new()))
}
