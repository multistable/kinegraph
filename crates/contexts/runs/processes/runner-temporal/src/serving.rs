// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner made from plain values, and its serving (Temporal runner §1, §2, §8): [`TemporalRunner::new`] is handed where Temporal is reached and the server's queues ([`Reached`]), the store, the deployments, the map of checked graphs, the waiters of held `read`s and the server's clock, and awaits nothing. It gives the runner that a start is handed and a [`Serving`], one future with its [`Stop`]; nothing of Temporal's library stands in either call.
//!
//! The serving connects by itself (`connect`): at each try it reads the files of the CA and of the API key where they are named, and connects; where that fails it says why, at `warn`, since a later try may mend it, and waits on the server's clock, from `FIRST_TRY_AGAIN` doubling to at most `MOST_APART`. Until it is connected, the runner answers each start as unavailable, and the start stays written (Temporal runner §1). Once connected, it serves the server's queue as [`ServerWorker`] does and looks at its runs (`look`): at once, and then every 5 minutes, it starts the program of each start whose run is pending (Temporal runner §8, the first row of its table; nothing else of the look is built).
//!
//! [`Stop`] ends the serving within [`DRAINED`] on the server's clock: the worker takes nothing more, and the library cancels each activity that it still carries after [`GRACEFUL`]. The serving is no `Send` future, since Temporal's worker runs on the thread that polls it: a host polls it on its own thread, and never spawns it.

mod connect;
mod look;
pub(crate) mod runner;
pub(crate) mod worker;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::pin::pin;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ::runner::Clock;
use futures_util::future::{Either, select};
use kept_deployments::KeptDeployments;
use kept_runs::KeptRuns;
use kept_starts::KeptStarts;
use starting::{CheckedGraphs, Waiters};
use temporalio_client::Url;
use temporalio_sdk::Runtime;
use temporalio_sdk::runtime::RuntimeOptions;
use tokio::sync::watch;

use self::runner::TemporalRunner;
use self::worker::{ServerWorker, Stopped};
use crate::Queues;

/// How long a stopped worker of the server's has before Temporal's library cancels each activity that it still carries.
pub(crate) const GRACEFUL: Duration = Duration::from_secs(8);

/// How long after its stop the serving ends, on the server's clock, whatever its worker still carries: within the 10 seconds of a host's drain.
pub(crate) const DRAINED: Duration = Duration::from_secs(9);

/// Where Temporal is reached and how, and the server's queues, as a server's settings say them (settings §2): plain values.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reached {
    /// Where Temporal is reached: a host and a port, as `runner.temporal.address` writes them.
    pub address: String,
    /// The Temporal namespace that the server works in.
    pub namespace: String,
    /// How the server speaks TLS to Temporal, or none where it speaks none.
    pub tls: Option<Tls>,
    /// The server's queue, where each run's program and the server's activities are.
    pub queue: String,
    /// The queue's name of each namespace of kinds that the settings name, by the namespace, [`runs::SPACE_IN_A_QUEUE`] in it as it is written.
    pub queues: BTreeMap<String, String>,
}

/// How the server speaks TLS to Temporal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tls {
    /// The file of certificates against which Temporal's is verified, in place of the system's own.
    pub ca: Option<PathBuf>,
    /// The file that holds the API key that proves the server to Temporal.
    pub api_key_file: Option<PathBuf>,
}

/// The address is no host and port that a URL can be written of: no later try mends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAnAddress;

/// What connects to Temporal, serves the server's queue and looks at the server's runs, until it is stopped.
pub struct Serving<S, D, C> {
    /// Where Temporal is reached and how.
    reached: Reached,
    /// The URL of the address.
    target: Url,
    /// The server's queues.
    queues: Queues,
    /// What keeps the runs and their starts.
    store: Arc<S>,
    /// What keeps the deployments.
    deployments: Arc<D>,
    /// The map of checked graphs.
    graphs: Arc<CheckedGraphs>,
    /// The held `read`s that a write of their run's record wakes.
    waiters: Arc<Waiters>,
    /// The server's clock.
    clock: Arc<C>,
    /// The runner, whose client the serving sets once it is connected.
    runner: TemporalRunner,
    /// Where the client is set.
    slot: Arc<OnceLock<temporalio_client::Client>>,
    /// Its stop.
    stop: Stop,
}

/// What stops a [`Serving`]: it can be called from any thread, and awaits nothing.
#[derive(Clone, Debug)]
pub struct Stop(Arc<watch::Sender<bool>>);

impl Stop {
    /// Stops the serving: it tries to connect no more, its worker takes nothing more, and it ends within 9 seconds on the server's clock.
    pub fn stop(&self) {
        self.0.send_replace(true);
    }

    /// Ends once the serving is stopped.
    async fn asked(&self) {
        let mut stopped = self.0.subscribe();
        let _ = stopped.wait_for(|stopped| *stopped).await;
    }
}

impl TemporalRunner {
    /// Returns the runner that a start is handed, and its serving, made from `reached` over `store`, `deployments`, `graphs`, `waiters` and `clock`: nothing is connected until the serving is polled, and the runner answers each start as unavailable until it is.
    ///
    /// # Errors
    ///
    /// [`NotAnAddress`] where no URL can be written of the address.
    pub fn new<S, D, C>(
        reached: Reached,
        store: Arc<S>,
        deployments: Arc<D>,
        graphs: Arc<CheckedGraphs>,
        waiters: Arc<Waiters>,
        clock: Arc<C>,
    ) -> Result<(Self, Serving<S, D, C>), NotAnAddress> {
        let scheme = if reached.tls.is_some() {
            "https"
        } else {
            "http"
        };
        let target =
            Url::parse(&format!("{scheme}://{}", reached.address)).map_err(|_| NotAnAddress)?;
        let slot = Arc::new(OnceLock::new());
        let runner = Self::waiting(Arc::clone(&slot), reached.queue.clone());
        let queues = Queues::new(reached.queue.clone(), reached.queues.clone());
        let serving = Serving {
            reached,
            target,
            queues,
            store,
            deployments,
            graphs,
            waiters,
            clock,
            runner: runner.clone(),
            slot,
            stop: Stop(Arc::new(watch::channel(false).0)),
        };
        Ok((runner, serving))
    }
}

impl<S, D, C> Serving<S, D, C>
where
    S: KeptRuns + KeptStarts + Send + Sync + 'static,
    D: KeptDeployments + Send + Sync + 'static,
    C: Clock,
{
    /// Returns what stops the serving.
    #[must_use]
    pub fn stop(&self) -> Stop {
        self.stop.clone()
    }

    /// Connects, serves and looks, as the module's head says, until it is stopped. Poll it on one thread: it is no `Send` future.
    ///
    /// # Errors
    ///
    /// [`Stopped`] where Temporal's library refuses the worker or ends it with an error, which is said at `error`; the serving does not connect again.
    pub async fn serve(self) -> Result<(), Stopped> {
        let connecting = pin!(connect::connected(
            &self.reached,
            &self.target,
            &*self.clock
        ));
        let Either::Left((client, _)) = select(connecting, pin!(self.stop.asked())).await else {
            return Ok(());
        };
        let _ = self.slot.set(client.clone());
        let (_runtime, worker) = self.worker(client)?;
        let stopper = worker.stopper();
        let serving = pin!(worker.serve());
        let looking = pin!(look::looking(&*self.store, &self.runner, &*self.clock));
        let stopping = pin!(async {
            self.stop.asked().await;
            stopper();
            self.clock.until(self.clock.now().later_by(DRAINED)).await;
        });
        match select(serving, select(looking, stopping)).await {
            Either::Left((served, _)) => served,
            Either::Right(_) => Ok(()),
        }
    }

    /// Returns the server's worker over `client`, with the runtime of Temporal's library that it runs in, which lives as long as it.
    fn worker(
        &self,
        client: temporalio_client::Client,
    ) -> Result<(Runtime, ServerWorker<D>), Stopped> {
        let refused = |what: &str| {
            log::error!("the server's worker of Temporal's is not made: {what}; the serving ends");
            Stopped
        };
        let runtime = Runtime::from_current_tokio(RuntimeOptions::default())
            .map_err(|_| refused("it is polled outside a runtime of tokio's"))?;
        let worker = ServerWorker::new(
            &runtime,
            client,
            &self.queues,
            Arc::clone(&self.store),
            Arc::clone(&self.deployments),
            Arc::clone(&self.graphs),
            Arc::clone(&self.waiters),
        )
        .map_err(|_| refused("Temporal's library refuses its options"))?;
        Ok((runtime, worker))
    }
}
