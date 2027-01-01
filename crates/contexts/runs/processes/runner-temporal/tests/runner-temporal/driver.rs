// SPDX-License-Identifier: Apache-2.0
//! The runners' suite's driver for the Temporal runner: each case on a development server of its own, its run's program carried by the server's own worker, which tells the driver each step's commands as the program issued them, and each attempt settled as the case says by a worker of Temporal's of the test's own, on the queue of the namespace `shop`, with time skipped for the program once the run was handed each message that the case hands it while it is open. The messages go through the Temporal runner. The one that comes before the run's first step is handed over while the run's start cannot be read; those of an open run, once its program has the answer to its first step's write; and that worker hands over the one that comes while the first attempt is at work, and settles the attempt once it is answered.

use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::num::{NonZeroU32, NonZeroU64};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::future::{BoxFuture, join};
use kinegraph_graphs::Name;
use kinegraph_runner::{Case, Driver, NotAnswered, Place, Ran, Runner, Unfinished};
use kinegraph_runner_temporal::{Queues, StepTold, TemporalRunner, raw};
use kinegraph_runs::{Command, MessageReply, RunId, Settled, Settlement};
use serde_json::Value;
use temporalio_client::Client;
use temporalio_common::ActivityDefinition;
use temporalio_common::data_converters::RawValue;
use temporalio_common::error::ApplicationFailure;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use temporalio_sdk::activities::{
    ActivityContext, ActivityDefinitions, ActivityError, ActivityImplementer, ExecutableActivity,
};
use temporalio_sdk::runtime::RuntimeOptions;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::carried::mounted::seen;
use crate::deployed::Deployed;
use crate::dev_server::DevServer;
use crate::limits::{begins, within};
use crate::shop;
use crate::stored::Stored;
use crate::temporal::{Rig, graphs};

/// The type of the activity of an attempt at a refund's work, the kind as its node writes it.
const REFUND: &str = "shop.refund@1";

/// The queue on which the jobs of the namespace `shop` go, which the settings name none for.
const SHOP: &str = "shop";

/// The longest that the driver waits for one case's run to end, its server's start counted, before the test fails, as [`within`] does.
pub(crate) const DEADLINE: Duration = Duration::from_secs(30);

/// Drives each case on a development server of its own, which is stopped once the case's run has ended. A case whose run's program does not end by its end is not answered [`Unfinished`]: it fails the test where it stands, with the case's name and what Temporal answered, or, where the program is still live at [`DEADLINE`], with the case's name and the last step of the rig that it began and no answer of Temporal's, and its server says how it stands.
pub(crate) struct OnTemporal;

impl Driver for OnTemporal {
    async fn drive(&self, case: &Case) -> Result<Ran, Unfinished> {
        let driven = async {
            let (_server, client) = DevServer::answering().await;
            drive_on(client, case).await
        };
        within(DEADLINE, &format!("the case `{}`", case.name), driven).await
    }
}

/// Runs `case` to its end on the server of `client`, and returns what was seen of its run.
///
/// # Errors
///
/// [`Unfinished`] where a worker is not made or stops with an error, the run asks for an attempt that the case does not settle, or the runner does not serve a message.
async fn drive_on(client: Client, case: &Case) -> Result<Ran, Unfinished> {
    let (watcher, mut steps) = unbounded_channel();
    let rig = Rig {
        client,
        store: Arc::new(Stored::default()),
        deployments: Arc::new(Deployed::default()),
        queues: Queues::new("kinegraph".to_owned(), BTreeMap::new()),
        watcher: Some(watcher),
        interceptor: None,
        waiters: Arc::default(),
    };
    rig.deploy(case);
    if case.sent_at(Place::Pending).next().is_some() {
        rig.store.hold_starts();
    }
    let graphs = graphs();
    let (answers, at_work) = unbounded_channel();
    let worker = Arc::new(CaseWorker::of(case, rig.runner(), answers));
    let runtime = Runtime::from_current_tokio(RuntimeOptions::default()).map_err(|_| Unfinished)?;
    let options = WorkerOptions::new(SHOP.to_owned())
        .register_activity::<Refund>(Arc::clone(&worker))
        .build();
    let mut jobs = Worker::new(&runtime, rig.client.clone(), options).map_err(|_| Unfinished)?;
    let stop = jobs.shutdown_handle();
    let carried = rig.serving(&graphs, async {
        let settling = jobs.run();
        let running = async {
            let run = rig.start(case, &graphs).await;
            let (replies, told) = handed(&rig, case, &run, at_work, &mut steps).await;
            let of = format!("the program of the case `{}`", case.name);
            rig.ended_of(&of, &run).await;
            stop();
            begins("the stop of the case's worker");
            (run, replies, told)
        };
        let (settled, ran) = join(settling, running).await;
        settled.ok().map(|()| ran)
    });
    let (run, replies, mut told) = Box::pin(carried).await.ok_or(Unfinished)?;
    if worker.unsettled.load(Ordering::SeqCst) {
        return Err(Unfinished);
    }
    let record = rig.record(&run).await;
    told.extend(drained(steps));
    let commands = issued(numbered(told, &run));
    Ok(Ran {
        run,
        record,
        replies: replies.map_err(|_| Unfinished)?,
        commands: Some(commands),
    })
}

/// Hands the run `run` of `rig`, through its runner, each message of `case` at its place but those of an attempt at work, which the case's worker hands over, and whose answers come on `at_work`: the one that comes before the first step while the store serves no reading of the run's start, which it serves once the run's program has taken the message's update; those of an open run once the history holds the answer to its first step's write and the end of a task of the program after it, so that the program has taken that answer and waits; skips time once no message is left but those of a run that ended, which it hands over once `steps` told the step that ended the run; and returns each answer, in the order of the messages, or why the runner gave none at the first that it did not serve, with each step that it heard of meanwhile.
async fn handed(
    rig: &Rig,
    case: &Case,
    run: &RunId,
    mut at_work: UnboundedReceiver<Result<MessageReply, NotAnswered>>,
    steps: &mut UnboundedReceiver<StepTold>,
) -> (Result<Vec<MessageReply>, NotAnswered>, Vec<StepTold>) {
    let (runner, space) = (rig.runner(), shop());
    let mut replies = Vec::new();
    begins("the message that comes before the run's first step");
    for message in case.sent_at(Place::Pending) {
        let taken = async {
            updated(rig, run).await;
            rig.store.let_starts_go();
        };
        let (reply, ()) = join(runner.message(&space, run, message.clone()), taken).await;
        replies.push(reply);
    }
    if case.sent_at(Place::Open).next().is_some() {
        // The first answer is to the reading of the run's start, and the second to the first step's write.
        let _ = seen(rig, run, EventType::ActivityTaskCompleted, 2).await;
    }
    begins("the messages of an open run");
    for message in case.sent_at(Place::Open) {
        replies.push(runner.message(&space, run, message.clone()).await);
    }
    begins("the messages of an attempt at work");
    for _ in case.sent_at(Place::AtWork) {
        replies.push(at_work.recv().await.unwrap());
    }
    rig.skip_time(run).await;
    let mut told = Vec::new();
    for message in case.sent_at(Place::Ended) {
        begins("the step that ends the run");
        while !told.iter().any(ends) {
            told.push(steps.recv().await.unwrap());
        }
        replies.push(runner.message(&space, run, message.clone()).await);
    }
    (replies.into_iter().collect(), told)
}

/// Waits until the history of the program of `run` holds an update that the program took.
pub(crate) async fn updated(rig: &Rig, run: &RunId) {
    begins("the wait for an update that a run's program took");
    let accepted = EventType::WorkflowExecutionUpdateAccepted;
    while !(rig.history(run).await.iter()).any(|event| event.event_type() == accepted) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Returns whether the step that `told` tells ended its run.
fn ends(told: &StepTold) -> bool {
    (told.commands.iter()).any(|command| match command {
        Command::Finish { key: _, ended: _ } => true,
        Command::Run(_) | Command::Cancel { key: _ } | Command::SetTimer { key: _, at: _ } => false,
    })
}

/// Returns each command that the steps of `told` were issued for, the steps in the order of their numbers.
pub(crate) fn issued(told: BTreeMap<NonZeroU64, Vec<Command>>) -> Vec<Command> {
    told.into_values().flatten().collect()
}

/// Returns the commands that each step of `run` that `steps` told was issued for, as [`numbered`] does.
pub(crate) fn by_step(
    steps: UnboundedReceiver<StepTold>,
    run: &RunId,
) -> BTreeMap<NonZeroU64, Vec<Command>> {
    numbered(drained(steps), run)
}

/// Returns each step that `steps` told and that was not heard.
fn drained(mut steps: UnboundedReceiver<StepTold>) -> Vec<StepTold> {
    std::iter::from_fn(|| steps.try_recv().ok()).collect()
}

/// Returns the commands that each step of `run` that `told` holds was issued for, by the step's number: a step told again, as where Temporal carried the program on from its history, is taken once, as it was last told, since a task that told a step and then failed is made again and tells the step anew, and Temporal holds the commands of the task that completed, which told it last.
fn numbered(told: Vec<StepTold>, run: &RunId) -> BTreeMap<NonZeroU64, Vec<Command>> {
    (told.into_iter())
        .filter(|told| told.run == *run)
        .map(|told| (told.step, told.commands))
        .collect()
}

/// The test's own worker of Temporal's, which settles each attempt at a case's work as the case says, once the first was handed the messages that come while it is at work, and keeps whether one was asked for that the case does not settle.
struct CaseWorker {
    /// The case.
    case: Case,
    /// The runner that hands the run a message.
    runner: TemporalRunner,
    /// Where it gives the answer to each.
    answers: UnboundedSender<Result<MessageReply, NotAnswered>>,
    /// Whether it was handed an attempt.
    begun: AtomicBool,
    /// Whether an attempt was asked for that the case does not settle.
    unsettled: AtomicBool,
}

impl CaseWorker {
    /// Returns the worker that settles the attempts of `case`, and hands its messages to `runner`, whose answers it gives on `answers`.
    fn of(
        case: &Case,
        runner: TemporalRunner,
        answers: UnboundedSender<Result<MessageReply, NotAnswered>>,
    ) -> Self {
        Self {
            case: case.clone(),
            runner,
            answers,
            begun: AtomicBool::new(false),
            unsettled: AtomicBool::new(false),
        }
    }

    /// Hands the run of the attempt that `input` is of, where it is the first that the worker was handed, each message of the case that comes while it is at work, and gives each answer.
    async fn hand(&self, input: &RawValue) {
        if self.begun.swap(true, Ordering::SeqCst) {
            return;
        }
        let Some(run) = job(input).and_then(|job| job["run"].as_str().map(ToOwned::to_owned))
        else {
            return;
        };
        let run = RunId(run);
        for message in self.case.sent_at(Place::AtWork) {
            let answer = self.runner.message(&shop(), &run, message.clone()).await;
            self.answers.send(answer).unwrap();
        }
    }

    /// Settles the attempt that `input`, an activity's argument, the job as a worker is handed it, is of: the node's settlement at the attempt's place, as [`Case::settlement`] reads it, given as the worker's result or its failure, a failure's `details` dropped, as no case of the suite settles one with any.
    fn settle(&self, input: &RawValue) -> Result<RawValue, ActivityError> {
        let settled = self.settled(input);
        match settled {
            Some(Settled::Given(Settlement::Result(result))) => {
                raw(&result).map_err(|_| self.unsettled())
            }
            Some(Settled::Given(Settlement::Failure(failure))) => {
                let given = ApplicationFailure::builder(failure.error.message.clone())
                    .type_name(failure.error.error_type.0.clone())
                    .non_retryable(!failure.retryable)
                    .maybe_next_retry_delay(failure.retry_after_seconds)
                    .build();
                Err(ActivityError::Application(Box::new(given)))
            }
            Some(Settled::Made(_) | Settled::Nothing) | None => Err(self.unsettled()),
        }
    }

    /// Returns how the case settles the attempt that `input` is of, none where it says none or `input` names no node and attempt.
    fn settled(&self, input: &RawValue) -> Option<Settled> {
        let job = job(input)?;
        let node: Name = serde_json::from_value(job.get("node")?.clone()).ok()?;
        let attempt = NonZeroU32::new(u32::try_from(job.get("attempt")?.as_u64()?).ok()?)?;
        self.case.settlement(&node, attempt).cloned()
    }

    /// Keeps that an attempt was asked for that the case does not settle, and returns the failure that the worker gives it.
    fn unsettled(&self) -> ActivityError {
        self.unsettled.store(true, Ordering::SeqCst);
        let failure = ApplicationFailure::builder("the case settles no such attempt".to_owned())
            .type_name("unsettled".to_owned())
            .non_retryable(true)
            .build();
        ActivityError::Application(Box::new(failure))
    }
}

/// Returns the job that `input`, an activity's argument, holds, none where it is no one value.
fn job(input: &RawValue) -> Option<Value> {
    let [payload] = input.payloads.as_slice() else {
        return None;
    };
    serde_json::from_slice(&payload.data).ok()
}

/// An attempt at a refund's work, as an activity of Temporal's, which [`CaseWorker`] settles.
struct Refund(PhantomData<()>);

impl ActivityDefinition for Refund {
    type Input = RawValue;
    type Output = RawValue;

    fn name(&self) -> &str {
        REFUND
    }
}

impl ExecutableActivity for Refund {
    type Implementer = CaseWorker;
    const REQUIRES_INSTANCE: bool = true;

    fn definition() -> Self {
        Self(PhantomData)
    }

    fn execute(
        receiver: Option<Arc<CaseWorker>>,
        _: ActivityContext,
        input: RawValue,
    ) -> BoxFuture<'static, Result<RawValue, ActivityError>> {
        Box::pin(async move {
            let worker = receiver.ok_or_else(|| {
                ActivityError::Application(Box::new(
                    ApplicationFailure::builder("no case worker".to_owned())
                        .non_retryable(true)
                        .build(),
                ))
            })?;
            worker.hand(&input).await;
            worker.settle(&input)
        })
    }
}

impl ActivityImplementer for CaseWorker {
    fn register_all(self: Arc<Self>, definitions: &mut ActivityDefinitions) {
        definitions.register_activity::<Refund>(self);
    }
}
