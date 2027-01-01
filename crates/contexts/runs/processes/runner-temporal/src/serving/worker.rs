// SPDX-License-Identifier: Apache-2.0
//! The server's own worker of Temporal's (Temporal runner §2, §8): on the server's queue, it carries each run's program and the server's two activities, and puts in the map of checked graphs each graph that a program asks for; a watched worker's programs each tell its watcher each step that they make, the commands that they issued for it in the order issued, which the runners' suite holds a runner to (foundations §3, L13); and an intercepted worker's programs make each call of Temporal's library through what a test puts before it.

use std::fmt;
use std::num::NonZeroU64;
use std::pin::pin;
use std::sync::Arc;

use access::Space;
use futures_util::future::{Either, select};
use kept_deployments::KeptDeployments;
use kept_runs::KeptRuns;
use kept_starts::KeptStarts;
use runs::{Command, RunId};
use starting::{CheckedGraphs, Waiters};
use temporalio_client::Client;
use temporalio_sdk::workflow_interceptors::WorkflowInterceptorConstructor;
use temporalio_sdk::{Runtime, Worker, WorkerOptions, WorkerRunError};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::Queues;
use crate::program::{Load, Program};
use crate::server::Served;

/// The server's own worker of Temporal's, with what keeps the deployments and the map of checked graphs, from which it loads each graph that a program asks for.
pub struct ServerWorker<D> {
    /// Temporal's worker.
    worker: Worker,
    /// The loads that the programs ask for.
    loads: UnboundedReceiver<Load>,
    /// What keeps the deployments.
    deployments: Arc<D>,
    /// The map of checked graphs.
    graphs: Arc<CheckedGraphs>,
}

/// One step of a run's program, as it told its watcher once it issued the step's commands, which may be told of a task that then fails, so that Temporal never got its commands. Where Temporal carries the program on from its history, it makes its steps again and tells each again, under the same number.
#[derive(Clone, Debug, PartialEq)]
pub struct StepTold {
    /// The run's space.
    pub space: Space,
    /// The run's id.
    pub run: RunId,
    /// The step's number in the run, counted from 1.
    pub step: NonZeroU64,
    /// The step's commands, in the order in which the program issued them.
    pub commands: Vec<Command>,
}

/// What a worker of the server's serves over: its store, what keeps the deployments, the map of checked graphs and the waiters of held `read`s.
type Over<S, D> = (Arc<S>, Arc<D>, Arc<CheckedGraphs>, Arc<Waiters>);

/// Temporal's library did not make the worker: its options, as this build gives them, or its connection, are refused, for the cause that it holds and says in the library's words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerRefused(String);

impl fmt::Display for WorkerRefused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The serving, or the server's worker, ended otherwise than by its stop: the worker was never made, for a cause that Temporal's library gave, or the library ended it with an error; it holds either and says it in the library's words.
#[derive(Debug)]
pub struct Stopped(Why);

/// Why the serving or the worker ended otherwise than by its stop.
#[derive(Debug)]
enum Why {
    /// The server's worker was never made, for the cause that Temporal's library gave, in its words.
    NotMade(String),
    /// Temporal's library ended the server's worker with the error that it gave.
    Ended(WorkerRunError),
}

impl Stopped {
    /// Returns that the serving ended before the server's worker was made, for `cause`, which Temporal's library gave, in its words.
    pub(crate) const fn not_made(cause: String) -> Self {
        Self(Why::NotMade(cause))
    }

    /// Returns why the serving ended, in fixed words that hold no text of the library's, as the log says it (security §4).
    pub(crate) const fn case(&self) -> &'static str {
        match self.0 {
            Why::NotMade(_) => "the server's worker of Temporal's was not made",
            Why::Ended(_) => "Temporal's library ended the server's worker",
        }
    }
}

impl fmt::Display for Stopped {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Why::NotMade(cause) => write!(
                formatter,
                "the server's worker of Temporal's was not made: {cause}"
            ),
            Why::Ended(error) => {
                write!(
                    formatter,
                    "Temporal's library ended the server's worker: {error}"
                )
            }
        }
    }
}

impl<D> ServerWorker<D>
where
    D: KeptDeployments + Send + Sync + 'static,
{
    /// Returns the worker of `runtime` that takes, through `client`, the server's queue of `queues`, where each run's program and the server's activities are, over `store`, `deployments` and `graphs`, the jobs going to the queues of `queues`; each write of a record that it makes is told to `waiters`. Once stopped, it has 8 seconds before Temporal's library cancels each activity that it still carries.
    ///
    /// # Errors
    ///
    /// [`WorkerRefused`] where Temporal's library refuses the worker.
    pub fn new<S>(
        runtime: &Runtime,
        client: Client,
        queues: &Queues,
        store: Arc<S>,
        deployments: Arc<D>,
        graphs: Arc<CheckedGraphs>,
        waiters: Arc<Waiters>,
    ) -> Result<Self, WorkerRefused>
    where
        S: KeptRuns + KeptStarts + Send + Sync + 'static,
    {
        let over = (store, deployments, graphs, waiters);
        Self::made(runtime, client, queues, over, None, None)
    }

    /// Returns the worker that [`ServerWorker::new`] returns, whose programs each tell `watcher` each step that it makes.
    ///
    /// # Errors
    ///
    /// [`WorkerRefused`] where Temporal's library refuses the worker.
    #[expect(
        clippy::too_many_arguments,
        reason = "each port is its own argument, as `new` takes them, beside the watcher"
    )]
    pub fn watched<S>(
        runtime: &Runtime,
        client: Client,
        queues: &Queues,
        store: Arc<S>,
        deployments: Arc<D>,
        graphs: Arc<CheckedGraphs>,
        waiters: Arc<Waiters>,
        watcher: UnboundedSender<StepTold>,
    ) -> Result<Self, WorkerRefused>
    where
        S: KeptRuns + KeptStarts + Send + Sync + 'static,
    {
        let over = (store, deployments, graphs, waiters);
        Self::made(runtime, client, queues, over, Some(watcher), None)
    }

    /// Returns the worker that [`ServerWorker::new`] returns, whose programs each make their calls of Temporal's library through the interceptor that `interceptor` makes, so that a test can hold back what Temporal answers.
    ///
    /// # Errors
    ///
    /// [`WorkerRefused`] where Temporal's library refuses the worker.
    #[expect(
        clippy::too_many_arguments,
        reason = "each port is its own argument, as `new` takes them, beside the interceptor"
    )]
    pub fn intercepted<S>(
        runtime: &Runtime,
        client: Client,
        queues: &Queues,
        store: Arc<S>,
        deployments: Arc<D>,
        graphs: Arc<CheckedGraphs>,
        waiters: Arc<Waiters>,
        interceptor: WorkflowInterceptorConstructor,
    ) -> Result<Self, WorkerRefused>
    where
        S: KeptRuns + KeptStarts + Send + Sync + 'static,
    {
        let over = (store, deployments, graphs, waiters);
        Self::made(runtime, client, queues, over, None, Some(interceptor))
    }

    /// Returns the worker that [`ServerWorker::new`] returns over `over`, its store, deployments, map of checked graphs and waiters, whose programs each tell `watcher` each step that it makes, and make their calls through what `interceptor` makes, where each is given.
    fn made<S>(
        runtime: &Runtime,
        client: Client,
        queues: &Queues,
        over: Over<S, D>,
        watcher: Option<UnboundedSender<StepTold>>,
        interceptor: Option<WorkflowInterceptorConstructor>,
    ) -> Result<Self, WorkerRefused>
    where
        S: KeptRuns + KeptStarts + Send + Sync + 'static,
    {
        let (store, deployments, graphs, waiters) = over;
        let (asks, loads) = unbounded_channel();
        let served = Served {
            store,
            deployments: Arc::clone(&deployments),
            graphs: Arc::clone(&graphs),
            waiters,
        };
        let held = Arc::clone(&graphs);
        let jobs = queues.clone();
        let options = WorkerOptions::new(queues.server().to_owned())
            .graceful_shutdown_period(super::GRACEFUL)
            .register_activities(served)
            .register_workflow_with_factory(move || {
                Program::new(
                    Arc::clone(&held),
                    asks.clone(),
                    jobs.clone(),
                    watcher.clone(),
                )
            })
            .map_err(|error| WorkerRefused(error.to_string()))?
            .register_workflow_interceptors(interceptor.into_iter().collect())
            .build();
        let worker = Worker::new(runtime, client, options)
            .map_err(|error| WorkerRefused(error.to_string()))?;
        Ok(Self {
            worker,
            loads,
            deployments,
            graphs,
        })
    }

    /// Returns what stops the worker once it is called: it takes nothing more, ends what it has taken, and [`ServerWorker::serve`] then ends.
    pub fn stopper(&self) -> impl Fn() + Send + Sync + 'static {
        self.worker.shutdown_handle()
    }

    /// Serves the server's queue until the worker is stopped, and loads each graph that a program asks for meanwhile.
    ///
    /// # Errors
    ///
    /// [`Stopped`] where Temporal's library ended the worker with an error, which it holds.
    pub async fn serve(self) -> Result<(), Stopped> {
        let Self {
            mut worker,
            loads,
            deployments,
            graphs,
        } = self;
        let serving = pin!(worker.run());
        let loading = pin!(load(loads, deployments, graphs));
        match select(serving, loading).await {
            Either::Left((ran, _)) => ran.map_err(|error| Stopped(Why::Ended(error))),
            Either::Right(((), serving)) => {
                serving.await.map_err(|error| Stopped(Why::Ended(error)))
            }
        }
    }
}

/// Puts in `graphs` each graph that a program asks for on `loads`, as [`CheckedGraphs::graph`] reads it from `deployments`, one after another, until no program can ask again.
async fn load<D: KeptDeployments>(
    mut loads: UnboundedReceiver<Load>,
    deployments: Arc<D>,
    graphs: Arc<CheckedGraphs>,
) {
    while let Some(load) = loads.recv().await {
        let Load {
            space,
            workflow,
            revision,
        } = load;
        if graphs
            .graph(&*deployments, &space, &workflow, &revision)
            .await
            .is_err()
        {
            log::warn!(
                "the graph of the revision {} of the space {} is not loaded: the program's task fails again, and asks again",
                revision.as_str(),
                space.as_str()
            );
        }
    }
}
