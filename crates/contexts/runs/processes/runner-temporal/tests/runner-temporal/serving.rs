// SPDX-License-Identifier: Apache-2.0
//! The Temporal runner made from plain values, on Temporal's development server: its serving connects by itself, looks at its runs and wakes held `read`s. Each test serves on tokio's runtime of one thread, as a host serves, with the server's clock one that the test moves (`moved.rs` of the runner port's tests), so that no test waits for a look's 5 minutes or a try's wait.

use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use access::Space;
use futures_util::future::{join, select};
use kinegraph_kept_runs::NotRead;
use kinegraph_runner::{Clock, Runner, Unavailable, case};
use kinegraph_runner_temporal::{ProgramId, Reached, Serving, TemporalRunner};
use kinegraph_runs::{Read, RunId};
use kinegraph_starting::{CheckedGraphs, read};
use log::Level;
use serde_json::{Value, json};
use temporalio_client::{Client, WorkflowCountOptions};

use crate::deployed::Deployed;
use crate::moved::MovedClock;
use crate::said::{listen, said_with};
use crate::stored::Stored;
use crate::temporal::{DevServer, Rig, graphs};
use crate::{instant, shop};

/// The longest that a test of the serving runs, its server's start counted.
const LIMIT: Duration = Duration::from_secs(60);

/// How long apart the runner looks at its runs (Temporal runner §8).
const LOOKED_AGAIN: Duration = Duration::from_mins(5);

/// How long a test lets the wall run between two moves of the clock.
const BETWEEN_MOVES: Duration = Duration::from_millis(10);

/// The instant at which the server's clock stands as a test begins.
const AT: &str = "2026-12-26T09:30:00Z";

/// A runner that carries out no run: a start that it is handed stays written, as one whose server stopped before it started the run's program.
struct Unstarted;

impl Runner for Unstarted {
    fn carry_out(
        &self,
        _space: &Space,
        _run: &RunId,
    ) -> impl Future<Output = Result<(), Unavailable>> + Send {
        ready(Err(Unavailable))
    }
}

/// The look starts the program of a start that no server carried out, once, and a look whose list the store did not serve says so, and the next look lists again.
///
/// Scenario: on one thread, the case `thin_small` is started in `shop` through runs' start with a runner that carries out no run, and each reading of its start is held unserved; the serving is made over the development server, and the first list of the starts of pending runs is not served. The serving looks at once, and then at each move of the clock 5 minutes on, until the store has been asked for the list four times; the readings are then let go, the server skips time for the program, and the program ends.
///
/// Expected behavior:
/// - the first look says at `warn` that the list is not served, and that the next look lists again;
/// - the second look starts the run's program, and the third, while its run is still pending, starts none: Temporal holds one program of the run's id, which ended by its end;
/// - the serving ends at its stop, with no error.
///
/// It breaks where a look carries out none of the starts that it lists, where a look whose list was not served says nothing, and where Temporal is asked to end a live program of the run's id as another is asked for, or that and to start a second after it: the program that the test skips time for is then no longer found, or does not end. Since it serves on one thread, it breaks too where the look holds its thread while it waits, in place of waiting on the clock: the test then does not end within its limit.
#[test]
fn a_start_that_no_server_carried_out_is_started_by_the_look_once() {
    listen();
    on_one_thread(|| async {
        let (server, client) = DevServer::answering().await;
        let rig = rig(client);
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let clock = Arc::new(MovedClock::new(instant(AT)));
        let (document, event) = (case.document, &case.event);
        let run = (rig.start_with(document, event, &graphs, &*clock, &Unstarted)).await;
        rig.store.hold_starts();
        rig.store.fail_lists(&[NotRead::Unavailable]);
        let (_, serving) = made(&rig, server.address(), &graphs, &clock);
        let stop = serving.stop();
        let looked = async {
            rig.store.looked(1).await;
            looks_until(&clock, &rig.store, 4).await;
            rig.store.let_starts_go();
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            stop.stop();
        };
        let (outcome, ()) = Box::pin(join(serving.serve(), looked)).await;
        outcome.unwrap();
        let said = said_with("the starts of pending runs are not listed");
        let warned = (said.iter()).filter(|(level, _)| *level == Level::Warn);
        assert_eq!(warned.count(), 1, "{said:?}");
        assert_eq!(programs(&rig.client, &run).await, 1);
    });
}

/// A held `read` is answered at a write of its run's record that the serving's worker makes, and not at its wait's end.
///
/// Scenario: on one thread, the case `thin_small` is started in `shop` with a runner that carries out no run; a `read` of its run after 1, held for 30 seconds on a clock that never moves, is begun; and the serving is made over the development server, and looks at once.
///
/// Expected behavior:
/// - the held `read` is answered with the record numbered 2, which the run's first step wrote.
///
/// It breaks where the write of the record tells the waiters nothing: the `read` then waits on a clock that never moves, and the test does not end within its limit.
#[test]
fn a_held_read_is_answered_at_a_write_of_its_run_s_record() {
    on_one_thread(|| async {
        let (server, client) = DevServer::answering().await;
        let rig = rig(client);
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let clock = Arc::new(MovedClock::new(instant(AT)));
        let (document, event) = (case.document, &case.event);
        let run = (rig.start_with(document, event, &graphs, &*clock, &Unstarted)).await;
        let body: Read =
            serde_json::from_value(json!({"run": run, "after": 1, "wait_seconds": 30})).unwrap();
        let (_, serving) = made(&rig, server.address(), &graphs, &clock);
        let stop = serving.stop();
        let held = async {
            let reply = read(&*rig.store, &rig.waiters, &*clock, &shop(), &body).await;
            stop.stop();
            reply.unwrap()
        };
        let (reply, outcome) = Box::pin(join(held, serving.serve())).await;
        outcome.unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply["number"], json!(2));
    });
}

/// A start taken while Temporal is away is kept, and runs once Temporal is back: the serving tries again, on the server's clock, until it connects, and its look then carries the start out.
///
/// Scenario: on one thread, a development server is started and stopped, and the serving is made over its address, where nothing answers now; the runner is asked to carry a run out, and the case `thin_small` is started in `shop` through runs' start and that runner. A development server is then started at that address, and the clock is moved a minute on, again and again, until the run's first step is written; the server skips time for the program, and the program ends.
///
/// Expected behavior:
/// - the runner answers that it is unavailable, and the start is answered and kept as a start of a pending run;
/// - a try that did not reach Temporal is said at `warn` with the address;
/// - the run's program ends by its end, and the serving ends at its stop, with no error.
///
/// It breaks where the serving stops trying after a try that fails: the run's first step is then never written, and the test does not end within its limit.
#[test]
fn a_start_taken_while_temporal_is_away_runs_once_temporal_is_back() {
    listen();
    on_one_thread(|| async {
        let (first, client) = DevServer::answering().await;
        let (address, port) = (first.address(), first.port());
        drop(first);
        let rig = rig(client);
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let clock = Arc::new(MovedClock::new(instant(AT)));
        let (runner, serving) = made(&rig, address.clone(), &graphs, &clock);
        let stop = serving.stop();
        let away = async {
            let unknown = RunId("0193f0a1-7c2e-7d4a-9b1e-2f6c8d0e4a51".to_owned());
            assert_eq!(runner.carry_out(&shop(), &unknown).await, Err(Unavailable));
            let (document, event) = (case.document, &case.event);
            let run = (rig.start_with(document, event, &graphs, &*clock, &runner)).await;
            let pending = kinegraph_kept_starts::KeptStarts::pending(&*rig.store).await;
            assert!(pending.unwrap().iter().any(|start| start.run == run));
            let back = DevServer::at(port);
            back.answered().await.unwrap();
            moving(&clock, Duration::from_mins(1), rig.store.made(2)).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            stop.stop();
            back
        };
        let (outcome, _back) = Box::pin(join(serving.serve(), away)).await;
        outcome.unwrap();
        let said = said_with(&format!("Temporal is not reached at {address}"));
        assert!(
            said.iter().any(|(level, _)| *level == Level::Warn),
            "{said:?}"
        );
    });
}

/// Runs `test` on tokio's runtime of one thread, and fails where it has not ended within [`LIMIT`].
fn on_one_thread<F: Future<Output = ()>>(test: impl FnOnce() -> F) {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async { tokio::time::timeout(LIMIT, test()).await.unwrap() });
}

/// Returns a rig over `client`, a store with no fault and no deployment, the server's queue `kinegraph` and none of a namespace's own.
fn rig(client: Client) -> Rig {
    Rig {
        client,
        store: Arc::new(Stored::default()),
        deployments: Arc::new(Deployed::default()),
        queues: kinegraph_runner_temporal::Queues::new("kinegraph".to_owned(), BTreeMap::new()),
        watcher: None,
        waiters: Arc::default(),
    }
}

/// Returns the runner and its serving, made from plain values: Temporal at `address`, with no TLS, in the namespace `default`, the server's queue `kinegraph`, over the rig's store, deployments and waiters, `graphs` and `clock`.
fn made(
    rig: &Rig,
    address: String,
    graphs: &Arc<CheckedGraphs>,
    clock: &Arc<MovedClock>,
) -> (TemporalRunner, Serving<Stored, Deployed, MovedClock>) {
    let reached = Reached {
        address,
        namespace: "default".to_owned(),
        tls: None,
        queue: "kinegraph".to_owned(),
        queues: BTreeMap::new(),
    };
    let (store, deployments) = (Arc::clone(&rig.store), Arc::clone(&rig.deployments));
    let (waiters, graphs, clock) = (
        Arc::clone(&rig.waiters),
        Arc::clone(graphs),
        Arc::clone(clock),
    );
    TemporalRunner::new(reached, store, deployments, graphs, waiters, clock).unwrap()
}

/// Moves `clock` on by a look's 5 minutes, again and again, until `store` has been asked for the starts of pending runs `looks` times.
async fn looks_until(clock: &MovedClock, store: &Stored, looks: u64) {
    moving(clock, LOOKED_AGAIN, store.looked(looks)).await;
}

/// Moves `clock` on by `by` after each [`BETWEEN_MOVES`] of the wall, until `until` ends: a wait on the clock that began after one move ends at a later one.
async fn moving(clock: &MovedClock, by: Duration, until: impl Future<Output = ()>) {
    let moves = async {
        loop {
            clock.move_to(clock.now().later_by(by));
            tokio::time::sleep(BETWEEN_MOVES).await;
        }
    };
    select(pin!(until), pin!(moves)).await;
}

/// Returns how many programs Temporal holds of the id of `run`, once one of them is seen to have ended by its end: Temporal's lists are written a little after what they list.
async fn programs(client: &Client, run: &RunId) -> usize {
    let id = ProgramId::of(&shop(), run);
    let query = |more: &str| format!("WorkflowId = '{}'{more}", id.as_str());
    let count = async |query: String| {
        let counted = client.count_workflows(query, WorkflowCountOptions::default());
        counted.await.unwrap().count()
    };
    while count(query(" AND ExecutionStatus = 'Completed'")).await == 0 {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    count(query("")).await
}
