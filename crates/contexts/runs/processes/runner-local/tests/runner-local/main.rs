// SPDX-License-Identifier: Apache-2.0
//! The local runner's tests, each on a runtime of one thread on which the runner's task is spawned: over runs' tables in SQLite, in memory, and, for the cases of `ended/on_postgres.rs`, in a schema of their own in the database that `KINEGRAPH_TEST_POSTGRES_URL` names, through a wrapper that counts their calls, plants an answer at a call, ends the server by force at a write and notes each write kept (`kept.rs`), each method named, and each plant refused at a method that does not give it (`plants.rs`); over releases' adapter in memory of the deployments, in which each of the runners' cases is live, and the texts that its tests keep, each included by its path; with starting's map of checked graphs, its waiters and its `start`, as the host hands them; with the runner port's clock that the test moves, which stands still until a test moves it; and with the lines that the runner says, by starting's `said.rs`, included by its path. A run is started by starting's `start`, and its jobs are handed out and settled through the runner, as a worker takes and settles them (`driver.rs`).

extern crate access as kinegraph_access;
extern crate deployments as kinegraph_deployments;
extern crate graphs as kinegraph_graphs;
extern crate kept_deployments as kinegraph_kept_deployments;
extern crate postgres as kinegraph_postgres;
extern crate releases as kinegraph_releases;
extern crate runner as kinegraph_runner;
extern crate runs as kinegraph_runs;

#[cfg(test)]
mod aside;
#[cfg(test)]
mod beats;
#[cfg(test)]
mod driver;
#[cfg(test)]
mod ended;
#[cfg(test)]
mod jobs;
#[cfg(test)]
#[path = "../../../../../releases/ports/kept-deployments/tests/kept-deployments/keeping.rs"]
#[expect(
    dead_code,
    reason = "these tests keep deployments through the adapter's `deploy`, and plant no fault of its but `Unavailable`"
)]
mod keeping_deployments;
#[cfg(test)]
mod kept;
#[cfg(test)]
#[path = "../../../../../releases/domain/deployments/tests/deployments/kept_texts.rs"]
#[expect(
    dead_code,
    reason = "these tests keep the revisions of the runners' cases by `kept` alone"
)]
mod kept_texts;
#[cfg(test)]
mod limits;
#[cfg(test)]
mod messages;
#[cfg(test)]
#[path = "../../../../ports/runner/tests/runner/moved.rs"]
mod moved;
#[cfg(test)]
mod order;
#[cfg(test)]
#[path = "../../../../../../utils/postgres/tests/postgres/place.rs"]
#[expect(
    dead_code,
    reason = "the file is shared; these tests take from it `Place`, `database`, `moving`, `row` and `run` alone"
)]
mod place;
#[cfg(test)]
mod plants;
#[cfg(test)]
mod refused;
#[cfg(test)]
#[path = "../../../../application/starting/tests/starting/said.rs"]
mod said;
#[cfg(test)]
mod settles;
#[cfg(test)]
mod suite;
#[cfg(test)]
mod unanswered;
#[cfg(test)]
mod wakes;

#[cfg(test)]
use std::future::Future;
#[cfg(test)]
use std::sync::Arc;

#[cfg(test)]
use access::Space;
#[cfg(test)]
use at_once::at_once;
#[cfg(test)]
use kept_runs::KeptRuns;
#[cfg(test)]
use kinegraph_deployments::Kept;
#[cfg(test)]
use kinegraph_runner::{Case, Clock, Unavailable, cases, message_cases};
#[cfg(test)]
use kinegraph_runner_local::{LocalRunner, Task};
#[cfg(test)]
use runs::record::Record;
#[cfg(test)]
use runs::{Instant, RunId, Start, StartVerdict};
#[cfg(test)]
use serde_json::{Value, json};
#[cfg(test)]
use starting::{CheckedGraphs, Waiters, start};
#[cfg(test)]
use tokio::task::JoinHandle;

#[cfg(test)]
use crate::keeping_deployments::Keeping;
#[cfg(test)]
use crate::kept::Store;
#[cfg(test)]
use crate::moved::MovedClock;

/// The instant at which a server's clock stands until a test moves it.
#[cfg(test)]
pub(crate) const AT: &str = "2026-12-24T09:00:00Z";

/// The task of a runner over the tests' adapters.
#[cfg(test)]
pub(crate) type Going = Task<Store, Keeping, MovedClock>;

/// What a runner is handed, as a host hands it: what keeps the runs, in its wrapper; what keeps the deployments; the map of checked graphs; the waiters of held reads; and the clock.
#[cfg(test)]
pub(crate) struct Server {
    /// What keeps the runs.
    pub(crate) store: Arc<Store>,
    /// What keeps the deployments.
    pub(crate) deployments: Arc<Keeping>,
    /// The map of checked graphs.
    pub(crate) graphs: Arc<CheckedGraphs>,
    /// The waiters of held reads.
    pub(crate) waiters: Arc<Waiters>,
    /// The clock.
    pub(crate) clock: Arc<MovedClock>,
}

#[cfg(test)]
impl Server {
    /// Returns a server over empty tables, in whose space `shop` the workflow of each of the runners' cases is live, with its clock at [`AT`].
    pub(crate) fn new() -> Self {
        Self::over(Store::default())
    }

    /// Returns a server over `store`, in whose space `shop` the workflow of each of the runners' cases is live, those of messages among them, with its clock at [`AT`].
    pub(crate) fn over(store: Store) -> Self {
        let server = Self {
            store: Arc::new(store),
            deployments: Arc::new(Keeping::default()),
            graphs: Arc::new(CheckedGraphs::default()),
            waiters: Arc::new(Waiters::default()),
            clock: Arc::new(MovedClock::new(instant(AT))),
        };
        let mut revisions: Vec<Kept> = Vec::new();
        for case in cases().into_iter().chain(message_cases()) {
            let revision = revision(&case);
            if !revisions
                .iter()
                .any(|kept| kept.workflow == revision.workflow)
            {
                revisions.push(revision);
            }
        }
        server.deployments.deploy(&shop(), &revisions);
        server
    }

    /// Returns the server that starts again over this one's store, as it finds it: the same tables and deployments, with nothing planted, an empty map of checked graphs, no waiter, and a clock where this one's stands.
    pub(crate) fn again(&self) -> Self {
        Self {
            store: Arc::new(self.store.again()),
            deployments: Arc::clone(&self.deployments),
            graphs: Arc::new(CheckedGraphs::default()),
            waiters: Arc::new(Waiters::default()),
            clock: Arc::new(MovedClock::new(self.now())),
        }
    }

    /// Returns a runner of the server and its task, not spawned.
    pub(crate) fn runner(&self) -> (LocalRunner, Going) {
        LocalRunner::new(
            Arc::clone(&self.store),
            Arc::clone(&self.deployments),
            Arc::clone(&self.graphs),
            Arc::clone(&self.waiters),
            Arc::clone(&self.clock),
        )
    }

    /// Returns a runner of the server, with the handle of its task, which is spawned on the runtime.
    pub(crate) fn going(&self) -> (LocalRunner, JoinHandle<()>) {
        let (runner, task) = self.runner();
        (runner, tokio::spawn(task.go_on()))
    }

    /// Starts a run of `case`'s workflow in `shop` with its event, by starting's `start`, which hands it to `runner`, and returns its id.
    pub(crate) async fn start(&self, runner: &LocalRunner, case: &Case) -> RunId {
        let body = json!({"workflow": workflow_of(case), "event": case.event});
        let body: Start = serde_json::from_value(body).unwrap();
        let reply = start(
            &*self.store,
            &*self.deployments,
            &self.graphs,
            runner,
            &*self.clock,
            &shop(),
            "ci-bot",
            &body,
        )
        .await
        .unwrap();
        assert_eq!(reply.verdict, StartVerdict::Started);
        reply.run
    }

    /// Returns the record of `run` in `shop` as the tables hold it, read past the wrapper, of a server whose store answers at once.
    pub(crate) fn record(&self, run: &RunId) -> Record {
        at_once(self.record_read(run)).unwrap()
    }

    /// Returns the record of `run` in `shop` as the tables hold it, read past the wrapper.
    pub(crate) async fn record_read(&self, run: &RunId) -> Record {
        let parts = self.store.tables().parts(&shop(), run, None).await;
        let parts = parts.unwrap().unwrap();
        Record::from_parts(parts.number, &parts.parts).unwrap()
    }

    /// Returns the record of `run` as [`Server::record_read`] does, read while the task of `runner` is inside no call of the store, so that every write that the record shows is one that the wrapper has noted. Where the store answers at once, a test never finds the task inside a call. Where a call waits, the read waits until the task is idle: it says so with its queue empty and each instant that came dealt with, and then waits for a call of a runner or a move of the clock, and the test makes neither before the read is answered. A server that is ended by force is never idle, so the read does not end: the test that ends it awaits [`Store::ended`](kept::Store::ended) beside it, and drops the read.
    ///
    /// # Errors
    ///
    /// [`Unavailable`] where the task has ended.
    pub(crate) async fn record_at_rest(
        &self,
        runner: &LocalRunner,
        run: &RunId,
    ) -> Result<Record, Unavailable> {
        if !self.store.answers_at_once() {
            let _ = runner.idle().await?;
        }
        Ok(self.record_read(run).await)
    }

    /// Returns where the server's clock stands.
    pub(crate) fn now(&self) -> Instant {
        self.clock.now()
    }

    /// Moves the server's clock to `at`.
    pub(crate) fn move_to(&self, at: Instant) {
        self.clock.move_to(at);
    }
}

/// Returns the revision of `case`'s workflow as it is kept: its document and its manifests.
#[cfg(test)]
pub(crate) fn revision(case: &Case) -> Kept {
    crate::kept_texts::kept(&workflow_of(case), case.document, case.manifests)
}

/// Returns the name of `case`'s workflow, as its document states it.
#[cfg(test)]
pub(crate) fn workflow_of(case: &Case) -> String {
    let document: Value = serde_json::from_str(case.document).unwrap();
    document["name"].as_str().unwrap().to_owned()
}

/// Returns the runners' case named `name`.
#[cfg(test)]
pub(crate) fn case(name: &str) -> Case {
    kinegraph_runner::case(name).unwrap()
}

/// Runs `test` to its end on a runtime of one thread, on which each runner's task is spawned; what is still spawned is dropped with the runtime.
#[cfg(test)]
pub(crate) fn on_one_thread<T>(test: impl Future<Output = T>) -> T {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime.block_on(test)
}

/// Returns the space `shop`.
#[cfg(test)]
pub(crate) fn shop() -> Space {
    "shop".parse().unwrap()
}

/// Returns the instant that `text` writes.
#[cfg(test)]
pub(crate) fn instant(text: &str) -> Instant {
    text.parse().unwrap()
}

/// What a runner and its task give can be sent between threads and lives as long as the program, over adapters that can be shared, so that a host can spawn the task, which tokio's `spawn` asks of it on a runtime of any kind, and a route that awaits a call of the runner gives what the listener can spawn.
///
/// Scenario: a runner's task's `go_on`, and the runner's `carry_out`, `message`, `take`, `beat`, `settle` and `idle`, are each handed to a function that takes a value that can be sent and lives as long as the program.
///
/// Expected behavior:
/// - it compiles; and each is dropped unasked.
#[test]
fn what_a_runner_and_its_task_give_can_be_sent_between_threads() {
    fn sent<T: Send + 'static>(_: T) {}
    fn sent_now<T: Send>(_: T) {}
    let server = Server::over(Store::default());
    let (runner, task) = server.runner();
    let key = runs::JobKey("k".to_owned());
    let attempt = std::num::NonZeroU32::MIN;
    let settlement = runs::Settlement::Result(json!({}));
    let settle = crate::driver::settle_of(&key, attempt, settlement);
    sent(task.go_on());
    sent_now(kinegraph_runner::Runner::carry_out(
        &runner,
        &shop(),
        &RunId("r".to_owned()),
    ));
    sent_now(crate::messages::sent(
        &runner,
        &RunId("r".to_owned()),
        crate::messages::nudge("m", "o"),
    ));
    sent(runner.take(&shop(), &crate::driver::take(None)));
    sent(runner.beat(&shop(), &crate::limits::beat_of(&key, attempt)));
    sent(runner.settle(&shop(), &settle));
    sent(runner.idle());
}
