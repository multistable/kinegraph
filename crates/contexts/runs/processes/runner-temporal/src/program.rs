// SPDX-License-Identifier: Apache-2.0
//! The program that carries a run, `kinegraph.run` (Temporal runner §2, §3, §4, §8): it reads the run's written start back, takes the revision's graph from the server's map of checked graphs by the run's space and its revision's digest, makes each step of the machine's, issues each step's commands in their order, asks for the record's write after each step that changes it, and ends once its last write is answered, or once a write is answered as not made, of a run that the store keeps no more as live (Temporal runner §8).

use std::future::ready;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::Duration;

use access::Space;
use check::Graph;
use graphs::{Digest, WorkflowName};
use machine::{Seen, apply, record_after, record_at_start};
use runs::record::{Record, RecordWrite};
use runs::{Attempt, Command, Instant, Occurrence, RunId, State, duration_of};
use serde_json::{Value, json};
use starting::CheckedGraphs;
use temporalio_common::RetryPolicy;
use temporalio_common::UntypedActivity;
use temporalio_common::data_converters::RawValue;
use temporalio_macros::{workflow, workflow_methods};
use temporalio_sdk::{
    ActivityOptions, TimerOptions, TimerResult, WorkflowCancellationToken, WorkflowContext,
    WorkflowResult,
};
use tokio::sync::mpsc::UnboundedSender;

use crate::StepTold;
use crate::begun::Begun;
use crate::crossing::{raw, read};
use crate::ended::outcome_of;
use crate::open::Open;
use crate::server::{RECORD_WRITE, START_READ, written};
use crate::untaken::Untaken;
use crate::{Activity, ActivityId, Issued, Queues, issued, taken, trace_of_draw};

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

/// The program `kinegraph.run`, made by the server's worker of Temporal's for each execution that it carries: the map of checked graphs, the queue of the loads that it asks for, the queues of the jobs, and the watcher of its steps, where it has one.
#[workflow]
pub(crate) struct Program {
    /// The server's map of checked graphs.
    graphs: Arc<CheckedGraphs>,
    /// Where it asks for a graph that the map does not hold.
    loads: UnboundedSender<Load>,
    /// The queues on which the jobs go.
    queues: Queues,
    /// Where it tells each step that it makes, where it is watched.
    watcher: Option<UnboundedSender<StepTold>>,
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
    /// Returns the program over the map `graphs`, asking for its loads on `loads`, with its jobs on `queues`, telling each step to `watcher` where it is given.
    pub(crate) const fn new(
        graphs: Arc<CheckedGraphs>,
        loads: UnboundedSender<Load>,
        queues: Queues,
        watcher: Option<UnboundedSender<StepTold>>,
    ) -> Self {
        Self {
            graphs,
            loads,
            queues,
            watcher,
        }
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
    Occurrence(Box<Occurrence>),
    /// A write of the record, of the number given, was answered as made.
    Written(NonZeroU64),
    /// A write of the record was answered as of a run that the store keeps no more as live: no run of its id, or one whose end was written.
    NotLive,
    /// What ended cannot be taken, for the reason given.
    Untaken(Untaken),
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
    /// Where it tells each step that it makes, where it is watched.
    watcher: Option<UnboundedSender<StepTold>>,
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
        return untaken(&ctx, Untaken::NoRunNamed).await;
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
        return untaken(&ctx, Untaken::StartUnread).await;
    };
    let Some(written) = answer.get("written").filter(|written| !written.is_null()) else {
        return Ok(ended());
    };
    let Some(begun) = Begun::read(written) else {
        return untaken(&ctx, Untaken::StartUnread).await;
    };
    let (graphs, loads, queues, watcher) = ctx.state(|program| {
        let graphs = Arc::clone(&program.graphs);
        let watcher = program.watcher.clone();
        (
            graphs,
            program.loads.clone(),
            program.queues.clone(),
            watcher,
        )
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
        watcher,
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
    async fn go_on(&mut self, first: Occurrence, now: Instant) -> Result<(), Untaken> {
        let mut ends = self.take(&first, now)?;
        while !ends {
            match self.open.next().await {
                Some(Arrived::Occurrence(occurrence)) => {
                    let occurrence = *occurrence;
                    let now = self.now()?;
                    ends = self.take(&occurrence, now)?;
                }
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => return Ok(()),
                Some(Arrived::Untaken(why)) => return Err(why),
                None => return Err(Untaken::NothingOpen),
            }
        }
        while self.writing > 0 {
            match self.open.next().await {
                Some(Arrived::Written(number)) => self.written(number),
                Some(Arrived::NotLive) => return Ok(()),
                Some(Arrived::Occurrence(_)) => {}
                Some(Arrived::Untaken(why)) => return Err(why),
                None => return Err(Untaken::WriteLost),
            }
        }
        Ok(())
    }

    /// Takes the answer of the write numbered `number`, which was made.
    fn written(&mut self, number: NonZeroU64) {
        self.writing = self.writing.saturating_sub(1);
        self.made = self.made.max(number);
    }

    /// Makes the step of `occurrence` at `now`, issues its commands in their order and then the record's write where the step changed the record, and returns whether the step ended the run. A timer, and the wait of a job before its attempt may start, is counted from the program's time as Temporal gives it as the step issues it (Temporal runner §3), which is later than `now` for the first step, the start's instant: so a timer ends at its instant, as it would had the start been carried out at once.
    ///
    /// # Errors
    ///
    /// Where the machine refuses the occurrence.
    fn take(&mut self, occurrence: &Occurrence, now: Instant) -> Result<bool, Untaken> {
        let state = self.state.as_ref();
        let step = apply(&self.graph, &self.revision, state, occurrence, now)
            .map_err(|_| Untaken::Refused)?;
        self.steps = self.steps.saturating_add(1);
        let after = record_after(
            &self.record,
            &self.graph,
            occurrence,
            now,
            &step,
            &self.seen,
        );
        let at_issue = self.now()?;
        let mut ends = false;
        let mut told = (self.watcher.as_ref()).map(|_| Vec::with_capacity(step.commands.len()));
        for command in &step.commands {
            match issued(command, &self.graph, &self.space, &self.run, &self.queues) {
                Issued::Activity(activity) => {
                    self.job(&activity, command, at_issue);
                    kept_told(&mut told, command);
                }
                Issued::Settled(settled) => {
                    (self.open).push(Box::pin(ready(Arrived::Occurrence(settled))));
                    kept_told(&mut told, command);
                }
                Issued::Timer { key, at } => {
                    let ctx = self.ctx.clone();
                    self.open.push(Box::pin(async move {
                        match ctx.timer(timer(until(at, at_issue))).await {
                            TimerResult::Fired => {
                                Arrived::Occurrence(Box::new(Occurrence::TimerFired { key }))
                            }
                            TimerResult::Cancelled => Arrived::Untaken(Untaken::TimerCancelled),
                        }
                    }));
                    kept_told(&mut told, command);
                }
                Issued::Nothing => kept_told(&mut told, command),
                Issued::End => {
                    ends = true;
                    kept_told(&mut told, command);
                }
            }
        }
        if let Some(told) = told {
            self.tell(told);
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

    /// Tells the watcher, where the program has one, the step just made, whose commands were issued as `commands` are.
    fn tell(&self, commands: Vec<Command>) {
        let (Some(watcher), Some(step)) = (&self.watcher, NonZeroU64::new(self.steps)) else {
            return;
        };
        let told = StepTold {
            space: self.space.clone(),
            run: self.run.clone(),
            step,
            commands,
        };
        // A watcher that has gone changes nothing of the run.
        let _ = watcher.send(told);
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
                None => Arrived::Untaken(Untaken::WriteUnread),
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
                ctx.timer(timer(until(not_before, now))).await;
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

    /// Returns the program's time, as Temporal gives it as the program takes an occurrence (Temporal runner §3).
    ///
    /// # Errors
    ///
    /// Where Temporal gives none.
    fn now(&self) -> Result<Instant, Untaken> {
        let time = self.ctx.workflow_time();
        time.map(Instant::of).ok_or(Untaken::NoTime)
    }
}

/// Keeps `command`, which its arm of the issue loop has just issued, among what the step's watcher is told, where the program has one (`told`), so the watcher is told the commands in the order in which the loop issued them.
fn kept_told(told: &mut Option<Vec<Command>>, command: &Command) {
    if let Some(told) = told {
        told.push(command.clone());
    }
}

/// Returns the options of a timer of `duration`, with a cancellation of its own, which Temporal's request that the program be cancelled does not reach: such a request stays in the program's history, and the program goes on to its run's end.
fn timer(duration: Duration) -> TimerOptions {
    TimerOptions::builder(duration)
        .cancellation_token(WorkflowCancellationToken::new())
        .build()
}

/// Returns how long a timer set at `now` waits until `at`: the time between them, to the millisecond above, and none where `at` is not after `now`, so that the timer ends at once: Temporal takes a timer of no length, and fires it at once.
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

/// Returns a trace for one job, made of the program's own random numbers, which Temporal keeps in its history, as [`trace_of_draw`] writes them.
fn trace(ctx: &WorkflowContext<Program>) -> String {
    trace_of_draw([ctx.random(), ctx.random(), ctx.random()])
}

/// Returns the options of an activity of the server's own under `id`: on the server's queue, which is the program's own, tried again until it is answered, at first after [`FIRST_WAIT`], and at most [`crate::TRIED_AGAIN`] apart, with a cancellation of its own, as a job's activity and a timer have, which Temporal's request that the program be cancelled does not reach.
fn server_options(id: &ActivityId) -> ActivityOptions {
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
async fn untaken(ctx: &WorkflowContext<Program>, why: Untaken) -> WorkflowResult<RawValue> {
    let why = why.says();
    log::error!("the program {} does not go on: {why}", ctx.workflow_id());
    ctx.force_task_fail(why.to_owned());
    std::future::pending().await
}
