// SPDX-License-Identifier: Apache-2.0
//! The program that carries a run, `kinegraph.run` (Temporal runner §2, §3, §4, §8): it reads the run's written start back, takes the revision's graph from the server's map of checked graphs by the start's digest, makes each step of the machine's, issues each step's commands in their order, asks for the record's write after each step that changes it, and ends once its last write is answered.

use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::Duration;

use access::Space;
use check::Graph;
use graphs::{Digest, WorkflowName};
use machine::{Seen, apply, record_after, record_at_start};
use runs::record::{Record, RecordWrite};
use runs::{Attempt, Command, Instant, Occurrence, RunId, Started, State, duration_of};
use serde_json::{Value, json};
use starting::CheckedGraphs;
use temporalio_common::RetryPolicy;
use temporalio_common::UntypedActivity;
use temporalio_common::data_converters::RawValue;
use temporalio_common::protos::temporal::api::enums::v1::TimeoutType;
use temporalio_common::protos::temporal::api::failure::v1::failure::FailureInfo;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::error::ActivityExecutionError;
use temporalio_sdk::{ActivityOptions, TimerResult, WorkflowContext, WorkflowResult};
use tokio::sync::mpsc::UnboundedSender;

use crate::crossing::{encoded_of, raw, read};
use crate::open::Open;
use crate::server::{RECORD_WRITE, START_READ, written};
use crate::{
    Activity, ActivityId, ApplicationFailure, Encoded, Issued, Outcome, Queues, Timeout, issued,
    settled,
};

/// The type of the program that carries a run: `kinegraph.run`.
pub const PROGRAM: &str = "kinegraph.run";

/// How long an activity of the server's own may run before Temporal tries it again: a reading of a start, with its graph's check, or a write of the record.
const SERVER_ACTIVITY: Duration = Duration::from_mins(1);

/// The first wait before Temporal tries an activity of the server's own again, which doubles at each try up to [`crate::TRIED_AGAIN`].
const FIRST_WAIT: Duration = Duration::from_secs(1);

/// A revision's graph that a program asks the server to put in its map of checked graphs, since the map did not hold it as the program was carried on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Load {
    /// The run's space.
    pub(crate) space: Space,
    /// The run's workflow.
    pub(crate) workflow: WorkflowName,
    /// The revision's digest.
    pub(crate) revision: Digest,
}

/// The program `kinegraph.run`, made by the server's worker of Temporal's for each execution that it carries: the map of checked graphs, the queue of the loads that it asks for, and the queues of the jobs.
#[workflow]
pub(crate) struct Program {
    /// The server's map of checked graphs.
    graphs: Arc<CheckedGraphs>,
    /// Where it asks for a graph that the map does not hold.
    loads: UnboundedSender<Load>,
    /// The queues on which the jobs go.
    queues: Queues,
}

#[workflow_methods(factory_only)]
impl Program {
    /// Carries the run that `argument` names, `{"space", "run"}`, to its end.
    #[run(name = "kinegraph.run")]
    pub(crate) async fn run(
        ctx: &mut WorkflowContext<Self>,
        argument: RawValue,
    ) -> WorkflowResult<RawValue> {
        carry(ctx.clone(), &argument).await
    }
}

impl Program {
    /// Returns the program over the map `graphs`, asking for its loads on `loads`, with its jobs on `queues`.
    pub(crate) const fn new(
        graphs: Arc<CheckedGraphs>,
        loads: UnboundedSender<Load>,
        queues: Queues,
    ) -> Self {
        Self {
            graphs,
            loads,
            queues,
        }
    }
}

/// What a run's program goes on from, as the reading of its written start answers: the start, the instant at which it was taken, the revision's digest, and what the runner saw of it, which its record holds (record §1).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Begun {
    /// The start that it was judged to.
    started: Started,
    /// The instant at which the start was taken.
    at: Instant,
    /// The revision's digest.
    revision: Digest,
    /// What the runner saw of the start.
    seen: Seen,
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
    fn read(value: &Value) -> Option<Self> {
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

/// Returns the argument of the program of the run `run` of `space`, and of the server's activities for it: `{"space", "run"}`.
pub(crate) fn argument(space: &Space, run: &RunId) -> Value {
    json!({"space": space.as_str(), "run": run.0})
}

/// Returns the space and the run that `value`, a program's or an activity's argument, names.
pub(crate) fn named(value: &Value) -> Option<(Space, RunId)> {
    let space = value.get("space")?.as_str()?.parse().ok()?;
    let run = RunId(value.get("run")?.as_str()?.to_owned());
    Some((space, run))
}

/// What ends of what the program asked for.
enum Arrived {
    /// An occurrence of the run's: an attempt that settled, or a timer that fired.
    Occurrence(Occurrence),
    /// A write of the record, of the number given, was answered as made.
    Written(NonZeroU64),
    /// A write of the record was answered as of a run that the store keeps no more as live: no run of its id, or one whose end was written.
    NotLive,
    /// What ended cannot be taken, for the reason given.
    Untaken(String),
}

/// A run that its program carries.
struct Carried {
    /// The program's context.
    ctx: WorkflowContext<Program>,
    /// The run's space.
    space: Space,
    /// The run's id.
    run: RunId,
    /// The checked graph of the run's revision.
    graph: Arc<Graph>,
    /// The revision's digest.
    revision: Digest,
    /// What the runner saw of the start.
    seen: Seen,
    /// The queues on which the jobs go.
    queues: Queues,
    /// The run's state, none before its first step.
    state: Option<State>,
    /// The run's record after its last step.
    record: Record,
    /// The number of the last write of the record that is known to be made.
    made: NonZeroU64,
    /// How many steps were made.
    steps: u64,
    /// How many writes of the record are not answered.
    writing: usize,
    /// What is open, each taken in the order in which Temporal's library ends it.
    open: Open<Arrived>,
}

/// Carries the run that `argument` names to its end, as the program `ctx`.
async fn carry(ctx: WorkflowContext<Program>, given: &RawValue) -> WorkflowResult<RawValue> {
    let named = read(given).ok().as_ref().and_then(named);
    let Some((space, run)) = named else {
        return untaken(&ctx, "its argument names no run".to_owned()).await;
    };
    let reading = ctx.execute_activity(
        UntypedActivity::new(START_READ),
        raw_of(&argument(&space, &run)),
        server_options(&ActivityId::start_read()),
    );
    let answer = match reading.await {
        Ok(answer) => read(&answer).ok(),
        Err(_) => None,
    };
    let Some(answer) = answer else {
        return untaken(&ctx, "its start's reading cannot be read".to_owned()).await;
    };
    let Some(written) = answer.get("written").filter(|written| !written.is_null()) else {
        return Ok(ended());
    };
    let Some(begun) = Begun::read(written) else {
        return untaken(&ctx, "its start's reading cannot be read".to_owned()).await;
    };
    let (graphs, loads, queues) = ctx.state(|program| {
        let graphs = Arc::clone(&program.graphs);
        (graphs, program.loads.clone(), program.queues.clone())
    });
    let Some(graph) = graphs.held_graph(&space, &begun.revision) else {
        return loading(&ctx, &loads, &space, &run, &begun).await;
    };
    let record = record_at_start(&begun.revision, &begun.started, begun.at, &begun.seen);
    let mut carried = Carried {
        ctx: ctx.clone(),
        space,
        run,
        graph,
        revision: begun.revision,
        seen: begun.seen,
        queues,
        state: None,
        made: record.number,
        record,
        steps: 0,
        writing: 0,
        open: Open::new(),
    };
    match carried
        .go_on(Occurrence::Started(begun.started), begun.at)
        .await
    {
        Ok(()) => Ok(ended()),
        Err(why) => untaken(&ctx, why).await,
    }
}

impl Carried {
    /// Takes `first`, the run's first occurrence, at `now`, and each occurrence after it as Temporal's library ends what it waits on, until the run ends and its last write is answered, or a write is answered as of a run that the store keeps no more as live.
    ///
    /// # Errors
    ///
    /// Why an occurrence cannot be taken.
    async fn go_on(&mut self, first: Occurrence, now: Instant) -> Result<(), String> {
        let mut ends = self.take(&first, now)?;
        while !ends {
            match self.open.next().await {
                Some(Arrived::Occurrence(occurrence)) => {
                    let now = self.now()?;
                    ends = self.take(&occurrence, now)?;
                }
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => return Ok(()),
                Some(Arrived::Untaken(why)) => return Err(why),
                None => return Err("nothing is open for it".to_owned()),
            }
        }
        while self.writing > 0 {
            match self.open.next().await {
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => return Ok(()),
                Some(Arrived::Occurrence(_)) => {}
                Some(Arrived::Untaken(why)) => return Err(why),
                None => return Err("a write of its record is lost".to_owned()),
            }
        }
        Ok(())
    }

    /// Takes the answer of the write numbered `number`, which was made.
    fn written(&mut self, number: NonZeroU64) {
        self.writing = self.writing.saturating_sub(1);
        self.made = self.made.max(number);
    }

    /// Makes the step of `occurrence` at `now`, issues its commands in their order and then the record's write where the step changed the record, and returns whether the step ended the run.
    ///
    /// # Errors
    ///
    /// Where the machine refuses the occurrence.
    fn take(&mut self, occurrence: &Occurrence, now: Instant) -> Result<bool, String> {
        let state = self.state.as_ref();
        let step = apply(&self.graph, &self.revision, state, occurrence, now)
            .map_err(|_| "the machine refuses its occurrence".to_owned())?;
        self.steps = self.steps.saturating_add(1);
        let after = record_after(
            &self.record,
            &self.graph,
            occurrence,
            now,
            &step,
            &self.seen,
        );
        let mut ends = false;
        for command in &step.commands {
            match issued(command, &self.space, &self.run, &self.queues) {
                Issued::Activity(activity) => self.job(&activity, command, now),
                Issued::Timer { key, at } => {
                    let ctx = self.ctx.clone();
                    self.open.push(Box::pin(async move {
                        match ctx.timer(until(at, now)).await {
                            TimerResult::Fired => {
                                Arrived::Occurrence(Occurrence::TimerFired { key })
                            }
                            TimerResult::Cancelled => {
                                Arrived::Untaken("a timer of its is cancelled".to_owned())
                            }
                        }
                    }));
                }
                Issued::End => ends = true,
            }
        }
        if after.number != self.record.number {
            let step_number = NonZeroU64::new(self.steps).unwrap_or(NonZeroU64::MIN);
            let id = ActivityId::record_write(step_number, &step.commands);
            self.write(&RecordWrite::of(&after, Some(self.made)), &id);
        }
        self.record = after;
        self.state = Some(step.state);
        Ok(ends)
    }

    /// Asks for `write`, a write of the record, by the record's write activity under `id`, which Temporal tries again until it is answered.
    fn write(&mut self, write: &RecordWrite, id: &ActivityId) {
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
                None => Arrived::Untaken("a write of its record cannot be read".to_owned()),
            }
        }));
    }

    /// Asks for the activity `activity` of `command`, a `run`, issued at `now`: after a timer until the instant before which its attempt must not start, where that is later than `now`.
    fn job(&mut self, activity: &Activity, command: &Command, now: Instant) {
        let Command::Run(attempt) = command else {
            return;
        };
        let attempt: Attempt = attempt.clone();
        let argument = activity.argument(&trace(&self.ctx)).as_ref().map(raw_of);
        let options = ActivityOptions::with_start_to_close_timeout(activity.start_to_close())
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
                ctx.timer(until(not_before, now)).await;
            }
            let Some(argument) = argument else {
                return Arrived::Untaken("a job's argument cannot be written".to_owned());
            };
            let ended = ctx.execute_activity(UntypedActivity::new(type_name), argument, options);
            let Some(outcome) = outcome_of(ended.await) else {
                return Arrived::Untaken("an activity's end cannot be read".to_owned());
            };
            let Ok(settlement) = settled(&outcome) else {
                return Arrived::Untaken("an activity's outcome cannot be read".to_owned());
            };
            let settlement = match settlement {
                runs::Settled::Given(given) => machine::settled(&graph, &attempt, given),
                made @ runs::Settled::Made(_) => made,
            };
            let key = attempt.key.clone();
            Arrived::Occurrence(Occurrence::AttemptSettled { key, settlement })
        }));
    }

    /// Returns the program's time, as Temporal gives it as the program takes an occurrence (Temporal runner §3).
    ///
    /// # Errors
    ///
    /// Where Temporal gives none.
    fn now(&self) -> Result<Instant, String> {
        let time = self.ctx.workflow_time();
        time.map(Instant::of)
            .ok_or_else(|| "Temporal gives no time for it".to_owned())
    }
}

/// Returns how Temporal's library ended an activity, `ended`, as the runner's own plain value; none where it ended otherwise than by its result, an application failure, or one of the three limits.
fn outcome_of(ended: Result<RawValue, ActivityExecutionError>) -> Option<Outcome> {
    let error = match ended {
        Ok(result) => return Some(Outcome::Completed(one_of(&result))),
        Err(ActivityExecutionError::Failed(error)) => error,
        Err(_) => return None,
    };
    let cause = error.failure().cause.as_deref()?;
    match cause.failure_info.as_ref()? {
        FailureInfo::ApplicationFailureInfo(info) => {
            let details = info.details.as_ref().map(|details| {
                let payloads = details.payloads.iter();
                payloads.map(encoded_of).collect::<Vec<_>>()
            });
            let delay = info.next_retry_delay;
            Some(Outcome::Failed(ApplicationFailure {
                failure_type: info.r#type.clone(),
                message: cause.message.clone(),
                details: details.unwrap_or_default(),
                non_retryable: info.non_retryable,
                next_retry_delay: delay.and_then(|delay| Duration::try_from(delay).ok()),
            }))
        }
        FailureInfo::TimeoutFailureInfo(info) => {
            let timeout = match TimeoutType::try_from(info.timeout_type).ok()? {
                TimeoutType::ScheduleToStart => Timeout::ScheduleToStart,
                TimeoutType::StartToClose => Timeout::StartToClose,
                TimeoutType::Heartbeat => Timeout::Heartbeat,
                TimeoutType::Unspecified | TimeoutType::ScheduleToClose => return None,
            };
            Some(Outcome::TimedOut(timeout))
        }
        FailureInfo::CanceledFailureInfo(_)
        | FailureInfo::TerminatedFailureInfo(_)
        | FailureInfo::ServerFailureInfo(_)
        | FailureInfo::ResetWorkflowFailureInfo(_)
        | FailureInfo::ActivityFailureInfo(_)
        | FailureInfo::ChildWorkflowExecutionFailureInfo(_)
        | FailureInfo::NexusOperationExecutionFailureInfo(_)
        | FailureInfo::NexusHandlerFailureInfo(_) => None,
    }
}

/// Returns the one value of an activity's result, `result`, as the runner's own plain value; where it holds no payload or more than one, a value of no encoding, which is read as not plain JSON.
fn one_of(result: &RawValue) -> Encoded {
    match result.payloads.as_slice() {
        [one] => encoded_of(one),
        [] | [_, _, ..] => Encoded {
            encoding: Vec::new(),
            data: Vec::new(),
        },
    }
}

/// Returns how long a timer set at `now` waits until `at`: the time between them, to the millisecond above, and none where `at` is not after `now`.
fn until(at: Instant, now: Instant) -> Duration {
    let seconds = at.seconds_since(now).as_f64().unwrap_or(0.0);
    let length = duration_of(seconds).unwrap_or(Duration::ZERO);
    let whole = Duration::from_millis(u64::try_from(length.as_millis()).unwrap_or(u64::MAX));
    if whole < length {
        whole.saturating_add(Duration::from_millis(1))
    } else {
        whole
    }
}

/// Returns a trace for one job, as version `00` of the W3C's Trace Context writes it in `traceparent`, made of the program's own random numbers, which Temporal keeps in its history: a trace's id of 16 bytes and a parent's id of 8, in lower-case hexadecimal, and the flags `00`.
fn trace(ctx: &WorkflowContext<Program>) -> String {
    let (high, low, parent): (u64, u64, u64) = (ctx.random(), ctx.random(), ctx.random());
    let nonzero = |number: u64| number.max(1);
    format!(
        "00-{high:016x}{:016x}-{:016x}-00",
        nonzero(low),
        nonzero(parent)
    )
}

/// Returns the options of an activity of the server's own under `id`: on the server's queue, which is the program's own, tried again until it is answered, at first after [`FIRST_WAIT`], and at most [`crate::TRIED_AGAIN`] apart.
fn server_options(id: &ActivityId) -> ActivityOptions {
    ActivityOptions::with_start_to_close_timeout(SERVER_ACTIVITY)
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
fn raw_of(value: &Value) -> RawValue {
    raw(value)
        .or_else(|_| raw(&Value::Null))
        .unwrap_or_else(|_| RawValue::new(Vec::new()))
}

/// Returns the program's end, with no value of its own: the record holds how the run ended (Temporal runner §8).
fn ended() -> RawValue {
    raw_of(&json!({}))
}

/// Asks the server to put the graph of `begun`'s revision of `run` in `space` in its map, and fails the program's task, with no command in it: Temporal hands the task again, by then with the graph held.
async fn loading(
    ctx: &WorkflowContext<Program>,
    loads: &UnboundedSender<Load>,
    space: &Space,
    run: &RunId,
    begun: &Begun,
) -> WorkflowResult<RawValue> {
    let load = Load {
        space: space.clone(),
        workflow: begun.seen.workflow.clone(),
        revision: begun.revision.clone(),
    };
    let _ = loads.send(load);
    log::info!(
        "the graph of the run {} of the space {} is being loaded: its program's task fails, and Temporal hands it again",
        run.0,
        space.as_str()
    );
    ctx.force_task_fail(format!(
        "the graph of the revision {} is being loaded",
        begun.revision.as_str()
    ));
    std::future::pending().await
}

/// Fails the program's task, with no command in it, for the reason `why`, which the server says at `error`: Temporal hands the task again, and the run waits for a build that takes it.
async fn untaken(ctx: &WorkflowContext<Program>, why: String) -> WorkflowResult<RawValue> {
    log::error!("the program {} does not go on: {why}", ctx.workflow_id());
    ctx.force_task_fail(why);
    std::future::pending().await
}
