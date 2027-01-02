// SPDX-License-Identifier: Apache-2.0
//! The worker's part of Temporal's library: a try to connect, Temporal's worker of a queue with an activity for each kind and version carried, and an attempt as Temporal hands it out.
//!
//! The worker names to Temporal's library one type for each kind and version that it carries, as a node writes the kind, such as `shop.refund@1`, and none that takes any type: Temporal's library fails at once a job of any other type that reaches the worker, as an application failure of the type `NotFoundError`, which the runner settles as `attempt.no_worker` (Temporal runner §5). Every argument reaches the activity as it crossed, however many there are, since the activity takes a raw value.

use std::cell::RefCell;
use std::error::Error;
use std::marker::PhantomData;
use std::pin::pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use futures_util::future::{BoxFuture, Either, join, select};
use reach::temporal::{Met, TRY_LIMIT, unconnected};
use runs::MaxJobs;
use temporalio_client::errors::{ClientConnectError, ClientNewError};
use temporalio_client::{Client, ClientOptions, Connection, ConnectionOptions, TlsOptions, Url};
use temporalio_common::ActivityDefinition;
use temporalio_common::data_converters::RawValue;
use temporalio_common::worker::WorkerDeploymentOptions;
use temporalio_sdk::activities::{
    ActivityContext, ActivityDefinitions, ActivityError, ActivityImplementer, ExecutableActivity,
};
use temporalio_sdk::runtime::RuntimeOptions;
use temporalio_sdk::runtime::worker_tuner::{FixedSizeSlotSupplier, TunerHolder};
use temporalio_sdk::{Runtime, Worker, WorkerOptions};
use tokio::net::lookup_host;
use tokio::time::error::Elapsed;
use tokio::time::{sleep, timeout};

use crate::activity::{Attempt, Stop, attempted};
use crate::connect::{Handed, Reaches};
use crate::serving::{Ended, Queue, Temporal, served};
use crate::{Told, Work};

/// How long a stopped worker waits for Temporal's worker of a queue to end. The work of every attempt is dropped by then, so what is left is Temporal's library's own: its polls, and what it is sending of attempts that ended before. A Temporal that answers ends a stopped worker's polls well within this. One that is away may never, since the library then asks again with no limit. After the wait its polls go on in the caller's runtime, until Temporal answers them or the runtime ends. A program that `kinegraph dev` stops is given ten seconds, and the worker ends by itself in less.
const ENDS_WITHIN: Duration = Duration::from_secs(5);

/// Serves the Temporal runner with the kinds of `carried`, as `told` says, until `stop` ends: on each queue it holds at most `max_jobs` attempts at once, and it sends a heartbeat for each at each `beat`. It tries to reach Temporal until it does, saying at `warn` each try that did not. Once stopped it begins no more work, drops the work of its attempts, whatever Temporal's library delivers, and gives nothing back for any, as a worker that dies gives nothing back. It ends then, or within five seconds where Temporal's library does not end its worker, as where Temporal is away, which it says at `warn`. The polls that the library left open then go on, until Temporal answers them or the runtime ends: each may still take one job, which is given no work, and whose attempt ends as one that nobody settles ends (worker §4). So let the runtime end with the serving.
///
/// Work whose attempt's deadline comes is dropped too, and nothing is given back for it. An error with which Temporal's library ends its worker is given only once the work in hand on that queue has ended, which is at its deadline at the latest.
///
/// A worker that carries no kind is told no queue, so it reaches Temporal and ends at once, with no error; and of two that `carried` holds under one kind and version, Temporal's library keeps the last. Its caller refuses either worker.
///
/// Poll it on one thread, on a runtime of tokio's: it is no `Send` future.
///
/// # Errors
///
/// [`Ended`] where Temporal's library makes no worker, or ends one with an error.
pub async fn serve<W: Work>(
    told: &Told,
    carried: Vec<W>,
    max_jobs: MaxJobs,
    beat: Duration,
    stop: impl Future<Output = ()>,
) -> Result<(), Ended> {
    let library = Library {
        address: told.address().to_owned(),
        target: target(told)?,
        namespace: told.temporal_namespace().to_owned(),
        runtime: Runtime::from_current_tokio(RuntimeOptions::default())
            .map_err(|error| Ended::NotMade(error.to_string()))?,
        max_jobs,
        activities: Activities {
            carried: carried.into_iter().map(Arc::new).collect(),
            beat,
            stop: Stop::default(),
        },
    };
    served(&library, told, stop).await
}

/// Returns the URL at which `told` says that Temporal is reached.
///
/// # Errors
///
/// [`Ended::NotMade`] where no URL can be written of the address: no later try mends it.
fn target(told: &Told) -> Result<Url, Ended> {
    let scheme = match told.tls() {
        Some(_) => "https",
        None => "http",
    };
    Url::parse(&format!("{scheme}://{}", told.address()))
        .map_err(|error| Ended::NotMade(error.to_string()))
}

/// Temporal's library, as a worker of the kinds `W` serves through it.
struct Library<W> {
    /// Where Temporal is reached, a host and a port, as the worker is told it.
    address: String,
    /// The URL of that address.
    target: Url,
    /// The Temporal namespace.
    namespace: String,
    /// The library's runtime, on tokio's own.
    runtime: Runtime,
    /// How many attempts the worker holds at once on each queue.
    max_jobs: MaxJobs,
    /// The activities, the same on each queue.
    activities: Activities<W>,
}

impl<W: Work> Reaches for Library<W> {
    type Client = Client;

    async fn tried(&self, handed: Option<Handed>) -> Result<Client, Met> {
        // The library says that a name is not found by a text alone, so the name is looked up here too: beside the connecting, which looks it up itself, so that a resolver that is slow to answer takes its time once.
        let connecting = join(
            lookup_host(&self.address),
            Connection::connect(connection(&self.target, handed)),
        );
        // The try's own limit: what the library bounds by itself is less, as `TRY_LIMIT` says.
        let (found, connected) = timeout(TRY_LIMIT, connecting)
            .await
            .map_err(|_: Elapsed| Met::NotReached)?;
        let connection = connected.map_err(|error| {
            if found.is_err() {
                Met::NameNotFound
            } else {
                met(&error)
            }
        })?;
        let options = ClientOptions::new(self.namespace.clone()).build();
        // The library fails so only by a plugin of its feature `experimental`, which this build leaves off; its type of the error is no empty one that a match could leave out.
        Client::new(connection, options).map_err(|_: ClientNewError| Met::NotMade)
    }
}

/// Returns what a try met whose connecting ended with `error`, its address's name found. The status of the library's first call is Temporal's answer only where nothing caused it and its metadata names gRPC's own type of content: of any other answer, as a proxy's page of HTML is, and of one that is cut, the library makes a status of its own.
fn met(error: &ClientConnectError) -> Met {
    let ClientConnectError::SystemInfoCallError(status) = error else {
        return unconnected(error);
    };
    let form = status.metadata().get("content-type");
    let grpc_s = form.is_some_and(|form| form.as_bytes().starts_with(b"application/grpc"));
    if grpc_s && status.source().is_none() {
        Met::Refused {
            code: format!("{:?}", status.code()),
        }
    } else {
        Met::NotReached
    }
}

/// Returns what one try connects to `target` with, over TLS with what `handed` holds where it is some.
fn connection(target: &Url, handed: Option<Handed>) -> ConnectionOptions {
    let mut options = ConnectionOptions::new(target.clone())
        // It bounds the opening of a connection's socket, also of one that the library opens again once a try has reached Temporal. It bounds no opening of TLS: a try's own limit bounds the first connection's, and nothing here bounds a later one's.
        .connect_timeout(TRY_LIMIT)
        .build();
    // A name may give an address that this machine has no way to. The library's balancing over a name's addresses, which is on unless it is told otherwise, would take that one at every try, since one that fails is the first to be ready; without it the addresses are tried in turn.
    options.dns_load_balancing = None;
    if let Some(Handed { ca, api_key }) = handed {
        options.tls_options = Some(TlsOptions::builder().maybe_server_root_ca_cert(ca).build());
        options.api_key = api_key;
    }
    options
}

impl<W: Work> Temporal for Library<W> {
    type Queue = Taking;

    fn queue(&self, client: &Client, name: &str) -> Result<Taking, Ended> {
        let options = options(name, self.max_jobs, &self.activities);
        let worker = Worker::new(&self.runtime, client.clone(), options)
            .map_err(|error| Ended::NotMade(error.to_string()))?;
        Ok(Taking {
            worker,
            stop: self.activities.stop.clone(),
        })
    }
}

/// Returns what Temporal's worker of the queue `queue` is made with, beside its client: `activities`, slots for `max_jobs` attempts at once, heartbeats that the library holds back no longer than a beat, no grace for the work of a stopped worker, as a worker over HTTP gives none, and no build, which Temporal would take for the version of a program's code.
fn options<W: Work>(queue: &str, max_jobs: MaxJobs, activities: &Activities<W>) -> WorkerOptions {
    let slots = FixedSizeSlotSupplier::new(usize::from(max_jobs.jobs()));
    let tuner = TunerHolder::builder()
        .workflow_task_slot_supplier(slots)
        .activity_task_slot_supplier(slots)
        .local_activity_task_slot_supplier(slots)
        .nexus_task_slot_supplier(slots)
        .build();
    let mut options = WorkerOptions::new(queue)
        .tuner(tuner)
        .max_heartbeat_throttle_interval(activities.beat)
        .default_heartbeat_throttle_interval(activities.beat)
        .graceful_shutdown_period(Duration::ZERO)
        .deployment_options(WorkerDeploymentOptions::from_build_id(String::new()));
    for work in &activities.carried {
        options = options.register_activities(activities.of(work));
    }
    options.build()
}

/// Temporal's worker of one queue.
struct Taking {
    /// Temporal's worker.
    worker: Worker,
    /// The worker's stop.
    stop: Stop,
}

impl Queue for Taking {
    fn stopper(&self) -> impl Fn() + use<> {
        let stop = self.stop.clone();
        let shut_down = self.worker.shutdown_handle();
        move || {
            // The attempts hear the stop before Temporal's library cancels them for it.
            stop.stop();
            shut_down();
        }
    }

    async fn serve(self) -> Result<(), Ended> {
        let Self { mut worker, stop } = self;
        let running = pin!(worker.run());
        let left = pin!(async {
            stop.heard().await;
            sleep(ENDS_WITHIN).await;
        });
        match select(running, left).await {
            Either::Left((ended, _)) => ended.map_err(|error| Ended::Stopped(error.to_string())),
            Either::Right(((), _)) => {
                log::warn!(
                    "Temporal's worker did not end within {} s of the worker's stop: it is waited for no longer",
                    ENDS_WITHIN.as_secs()
                );
                Ok(())
            }
        }
    }
}

/// The activities of a worker, one for each kind and version that it carries.
struct Activities<W> {
    /// The kinds.
    carried: Vec<Arc<W>>,
    /// How often a heartbeat is sent for an attempt.
    beat: Duration,
    /// The worker's stop.
    stop: Stop,
}

impl<W> Activities<W> {
    /// Returns the activity of `work`.
    fn of(&self, work: &Arc<W>) -> Carried<W> {
        Carried {
            work: Arc::clone(work),
            beat: self.beat,
            stop: self.stop.clone(),
        }
    }
}

/// One kind and version carried, which does the attempts that Temporal's library hands its activity.
struct Carried<W> {
    /// The kind.
    work: Arc<W>,
    /// How often a heartbeat is sent for an attempt.
    beat: Duration,
    /// The worker's stop.
    stop: Stop,
}

thread_local! {
    /// The kind and version whose activity this thread is naming to Temporal's library. The library asks an activity its name by its type of Rust's, through [`ExecutableActivity::definition`], which is handed nothing, and one type here is of every kind; it asks as the activity is registered, on the thread that registers it. It asks again only for the text of an error, where an interceptor hands the activity arguments of another type, and this worker has no interceptor.
    static NAMING: RefCell<String> = const { RefCell::new(String::new()) };
}

impl<W: Work> ActivityImplementer for Carried<W> {
    fn register_all(self: Arc<Self>, definitions: &mut ActivityDefinitions) {
        NAMING.set(self.work.kind().to_owned());
        definitions.register_activity::<OneKind<W>>(self);
    }
}

/// The activity of one kind and version, as Temporal's library names it.
struct OneKind<W> {
    /// The kind and version, as a node writes them.
    name: String,
    /// The kinds that the activity is of.
    of: PhantomData<fn() -> W>,
}

impl<W: Work> ActivityDefinition for OneKind<W> {
    type Input = RawValue;
    type Output = RawValue;

    fn name(&self) -> &str {
        &self.name
    }
}

impl<W: Work> ExecutableActivity for OneKind<W> {
    type Implementer = Carried<W>;
    const REQUIRES_INSTANCE: bool = true;

    fn definition() -> Self {
        Self {
            name: NAMING.with_borrow(Clone::clone),
            of: PhantomData,
        }
    }

    fn execute(
        receiver: Option<Arc<Carried<W>>>,
        context: ActivityContext,
        given: RawValue,
    ) -> BoxFuture<'static, Result<RawValue, ActivityError>> {
        Box::pin(async move {
            // The library hands the instance to each activity that says it requires one.
            let Some(carried) = receiver else {
                return Err(ActivityError::WillCompleteAsync);
            };
            let Carried { work, beat, stop } = &*carried;
            attempted(&**work, &given, &context, *beat, stop).await
        })
    }
}

impl Attempt for ActivityContext {
    fn activity(&self) -> &str {
        &self.info().activity_id
    }

    fn program(&self) -> Option<&str> {
        self.info().workflow_id.as_deref()
    }

    fn started(&self) -> Option<SystemTime> {
        self.info().started_time
    }

    fn deadline(&self) -> Option<SystemTime> {
        self.info().deadline
    }

    async fn cancelled(&self) {
        Self::cancelled(self).await;
    }

    async fn beat(&self) {
        // A heartbeat fails only where its details are not written, and it has none.
        let _ = self.record_heartbeat(RawValue::new(Vec::new())).await;
    }
}

#[cfg(test)]
mod tests;
