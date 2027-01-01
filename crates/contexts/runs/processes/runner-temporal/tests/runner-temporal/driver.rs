// SPDX-License-Identifier: Apache-2.0
//! The runners' suite's driver for the Temporal runner: each case on a development server of its own, its run's program carried by the server's own worker, which tells the driver each step's commands as the program issued them, and each attempt settled as the case says by a worker of Temporal's of the test's own, on the queue of the namespace `shop`, with time skipped for the program.

use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::num::{NonZeroU32, NonZeroU64};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use futures_util::future::{BoxFuture, join};
use kinegraph_graphs::Name;
use kinegraph_runner::{Case, Driver, Ran, Unfinished};
use kinegraph_runner_temporal::{Queues, StepTold, raw};
use kinegraph_runs::{Command, RunId, Settled, Settlement};
use serde_json::Value;
use temporalio_client::Client;
use temporalio_common::ActivityDefinition;
use temporalio_common::data_converters::RawValue;
use temporalio_common::error::ApplicationFailure;
use temporalio_sdk::activities::{
    ActivityContext, ActivityDefinitions, ActivityError, ActivityImplementer, ExecutableActivity,
};
use temporalio_sdk::runtime::RuntimeOptions;
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};

use crate::deployed::Deployed;
use crate::dev_server::DevServer;
use crate::limits::{begins, within};
use crate::stored::Stored;
use crate::temporal::{Rig, graphs};

/// The type of the activity of an attempt at `refund`'s work, the kind as its node writes it.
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
/// [`Unfinished`] where a worker is not made or stops with an error, or the run asks for an attempt that the case does not settle.
async fn drive_on(client: Client, case: &Case) -> Result<Ran, Unfinished> {
    let (watcher, steps) = unbounded_channel();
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
    let graphs = graphs();
    let worker = Arc::new(CaseWorker::of(case));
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
            rig.skip_time(&run).await;
            let of = format!("the program of the case `{}`", case.name);
            rig.ended_of(&of, &run).await;
            stop();
            begins("the stop of the case's worker");
            run
        };
        let (settled, run) = join(settling, running).await;
        settled.ok().map(|()| run)
    });
    let run = Box::pin(carried).await.ok_or(Unfinished)?;
    if worker.unsettled.load(Ordering::SeqCst) {
        return Err(Unfinished);
    }
    let record = rig.record(&run).await;
    let commands = issued(by_step(steps, &run));
    Ok(Ran {
        run,
        record,
        commands: Some(commands),
    })
}

/// Returns each command that the steps of `told` were issued for, the steps in the order of their numbers.
pub(crate) fn issued(told: BTreeMap<NonZeroU64, Vec<Command>>) -> Vec<Command> {
    told.into_values().flatten().collect()
}

/// Returns the commands that each step of `run` that `steps` told was issued for, by the step's number: a step told again, as where Temporal carried the program on from its history, is taken once, as it was last told, since a task that told a step and then failed is made again and tells the step anew, and Temporal holds the commands of the task that completed, which told it last.
pub(crate) fn by_step(
    mut steps: UnboundedReceiver<StepTold>,
    run: &RunId,
) -> BTreeMap<NonZeroU64, Vec<Command>> {
    let mut by_step: BTreeMap<NonZeroU64, Vec<Command>> = BTreeMap::new();
    while let Ok(told) = steps.try_recv() {
        if told.run == *run {
            by_step.insert(told.step, told.commands);
        }
    }
    by_step
}

/// The test's own worker of Temporal's, which settles each attempt at a case's `refund` as the case says, and keeps whether one was asked for that the case does not settle.
struct CaseWorker {
    /// The case.
    case: Case,
    /// Whether an attempt was asked for that the case does not settle.
    unsettled: AtomicBool,
}

impl CaseWorker {
    /// Returns the worker that settles the attempts of `case`.
    fn of(case: &Case) -> Self {
        Self {
            case: case.clone(),
            unsettled: AtomicBool::new(false),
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
        let [payload] = input.payloads.as_slice() else {
            return None;
        };
        let job: Value = serde_json::from_slice(&payload.data).ok()?;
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

/// An attempt at `refund`'s work, as an activity of Temporal's, which [`CaseWorker`] settles.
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
            worker.settle(&input)
        })
    }
}

impl ActivityImplementer for CaseWorker {
    fn register_all(self: Arc<Self>, definitions: &mut ActivityDefinitions) {
        definitions.register_activity::<Refund>(self);
    }
}
