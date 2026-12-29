// SPDX-License-Identifier: Apache-2.0
//! What one worker of the Rust library does on a server of each runner (worker §5): the program and the kinds are the same, and the variables alone say which runner is served. And how a worker on Temporal ends, sends its heartbeats and answers a job of a kind that it does not carry, each read in the run's record, or in Temporal by the pinned `temporal`.
//!
//! Each server is in development, in a folder of the test's own, and a server of the Temporal runner stands over a development server of Temporal's that the test starts. Each worker but the program's runs on a runtime of its own, on a thread of its own, told by variables that the test gives.

use std::collections::HashMap;
use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use schemars::JsonSchema;
use sdk::{Effect, Failed, Job, NotRun, Retryable, StatedFailure, Worker, effect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::on_temporal::ready_on;
use super::{read, working};
use crate::built::example;
use crate::dev_process::{DevProcess, NAMESPACE};
use crate::developing::DOCUMENT;
use crate::running::{DEVELOPMENT, PATIENCE, Running, posted, within};
use crate::shared::folder;

/// The pinned `temporal`, as `cargo xtask doctor --install` puts it in `target/tools`.
const TEMPORAL: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/../tools/bin/temporal");

/// A `timeout_seconds` that no test reaches.
const LONG: u64 = 3600;

/// The runners, of each of which a test starts a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    /// The local runner, by a worker told no runner.
    Local,
    /// The Temporal runner.
    Temporal,
}

/// A server of one runner, with what a worker of it is told, and the Temporal that it stands over, where it does.
struct Served {
    /// The server.
    _running: Running,
    /// Where it is reached.
    address: SocketAddr,
    /// The variables of its workers.
    variables: Vec<(&'static str, String)>,
    /// Temporal's development server.
    temporal: Option<DevProcess>,
}

impl Served {
    /// Starts a server of the runner `told` in the folder `at`.
    fn by(told: Told, at: &Path) -> Self {
        match told {
            Told::Local => {
                let (running, address) = Running::ready_in(at, &DEVELOPMENT);
                Self {
                    _running: running,
                    address,
                    variables: vec![
                        ("KINEGRAPH_SERVER", format!("http://{address}")),
                        ("KINEGRAPH_SPACE", "shop".to_owned()),
                    ],
                    temporal: None,
                }
            }
            Told::Temporal => {
                let temporal = DevProcess::listening();
                let (running, address) = ready_on(at, &temporal.address(), NAMESPACE);
                Self {
                    _running: running,
                    address,
                    variables: vec![
                        ("KINEGRAPH_RUNNER_KIND", "temporal".to_owned()),
                        ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", temporal.address()),
                    ],
                    temporal: Some(temporal),
                }
            }
        }
    }

    /// Starts `worker` as this server's workers are told.
    fn worked(&self, worker: Worker) -> Working {
        let told = (self.variables.iter())
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect::<HashMap<_, _>>();
        let halt = Arc::new(AtomicBool::new(false));
        Working {
            thread: working(worker, told, Arc::clone(&halt)),
            halt,
        }
    }

    /// Deploys the workflows of `documents` in `shop` with the manifests of the kinds that `worker` carries.
    fn deployed(&self, documents: &[Value], worker: &Worker) {
        let lock: Value = serde_json::from_str(&worker.lock_file().unwrap()).unwrap();
        self.deployed_with(documents, &lock);
    }

    /// Deploys the workflows of `documents` in `shop` with the manifests of `lock`, a lock file.
    fn deployed_with(&self, documents: &[Value], lock: &Value) {
        let workflows = documents
            .iter()
            .map(|document| json!({"document": document}));
        let deployment = json!({
            "workflows": workflows.collect::<Vec<_>>(),
            "manifests": lock["kinds"],
        });
        let body = deployment.to_string();
        let deployed = posted(self.address, "releases/deploy", "", body.as_bytes());
        assert_eq!(deployed.status, 200, "{}", deployed.json());
    }

    /// Starts a run of the workflow `name` of an order, and returns its id.
    fn started(&self, name: &str) -> Value {
        let start = json!({"workflow": name, "event": {"order_id": "o1"}}).to_string();
        let started = posted(self.address, "runs/start", "", start.as_bytes()).json();
        assert_eq!(started["verdict"], "started", "{started}");
        started["run"].clone()
    }

    /// Returns the record of `run` once its status is `status`; fails where it is not within the tests' patience.
    fn come_to(&self, run: &Value, status: &str) -> Value {
        let mut record = Value::Null;
        let came = within(PATIENCE, || {
            record = read(self.address, &json!({"run": run})).1;
            record["run"]["status"] == status
        });
        assert!(came, "the run is not {status}: {record}");
        record
    }
}

/// A worker that serves on a thread of its own.
struct Working {
    /// Its thread, which gives what its `serve` gave.
    thread: JoinHandle<Result<(), NotRun>>,
    /// What stops it.
    halt: Arc<AtomicBool>,
}

impl Working {
    /// Stops the worker, and returns what its `serve` gave; fails where it does not end within the tests' patience.
    fn stopped(self) -> Result<(), NotRun> {
        self.halt.store(true, Ordering::Relaxed);
        self.ended()
    }

    /// Returns what the worker's `serve` gave once it ends of itself; fails where it does not within the tests' patience.
    fn ended(self) -> Result<(), NotRun> {
        assert!(
            within(PATIENCE, || self.thread.is_finished()),
            "the worker did not end"
        );
        self.thread.join().unwrap()
    }
}

/// What a call to the desk takes: an order.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Order {
    /// The order.
    #[schemars(transform = kinegraph_sdk::takes::expression)]
    order_id: String,
}

/// What the desk says.
#[derive(Serialize, JsonSchema)]
struct Said {
    /// Its words.
    words: String,
}

/// When the desk opens again.
#[derive(Serialize, JsonSchema)]
struct Window {
    /// The hour at which it opens.
    opens_at: String,
}

/// The desk is closed.
const CLOSED: StatedFailure<Window> =
    StatedFailure::new("shop.closed", "The desk is closed until it opens again.");

/// Returns the kind `name` of the shop, whose handler is `handler`, with one example.
fn kind<F, W>(name: &str, handler: F) -> Effect<Order, Said>
where
    F: Fn(Job, Order) -> W + Send + Sync + 'static,
    W: Future<Output = Result<Said, Failed>> + Send + 'static,
{
    let order_id = "o1".to_owned();
    let words = "o1".to_owned();
    effect(name, "Call the desk for an order.", handler).example(Order { order_id }, Said { words })
}

/// Returns `shop.echo@1`, which gives the order back in the desk's words.
fn echo() -> Effect<Order, Said> {
    kind("shop.echo@1", async |_job, config: Order| {
        let words = format!("{} is served", config.order_id);
        Ok(Said { words })
    })
}

/// Returns `shop.close@1`, which finds the desk closed, says when it opens, and asks for a wait.
fn close() -> Effect<Order, Said> {
    let closed = async |_job, config: Order| {
        let message = format!("closed for {} until nine", config.order_id);
        let opens_at = "09:00".to_owned();
        Err(CLOSED
            .failed_with(message, Retryable::Yes, &Window { opens_at })
            .retry_after(Duration::from_secs(5)))
    };
    kind("shop.close@1", closed).failure(&CLOSED)
}

/// Returns `shop.wait@1`, whose work says by `begun` that it began, and then never ends.
fn wait(begun: &Arc<AtomicBool>) -> Effect<Order, Said> {
    let begun = Arc::clone(begun);
    kind("shop.wait@1", move |_job, _config| {
        begun.store(true, Ordering::Relaxed);
        std::future::pending()
    })
}

/// Returns a workflow of one node, `call`, of the kind `kind`, given the order of the run's input, whose `timeout_seconds` is `timeout`, and which is tried once.
fn calling(name: &str, kind: &str, timeout: u64) -> Value {
    let call = json!({
        "id": "call",
        "kind": kind,
        "with": {"order_id": {"$expr": "input.order_id"}},
        "timeout_seconds": timeout,
        "retry": {"attempts": 1},
    });
    json!({
        "kinegraph": 1,
        "name": name,
        "nodes": [{"id": "start", "kind": "on_start@1"}, call],
        "edges": [{"from": "start", "to": "call"}],
        "output": {"done": true},
    })
}

/// Returns the failure of each attempt at the node `call` in `record`.
fn failures(record: &Value) -> Vec<Value> {
    let firings = record["firings"].as_array().unwrap();
    let call = (firings.iter())
        .find(|firing| firing["node"] == "call")
        .unwrap();
    (call["attempts"].as_array().unwrap().iter())
        .map(|attempt| attempt["failure"].clone())
        .collect()
}

/// A worker's program, killed where its test ends first.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _killed = self.0.kill();
        let _waited = self.0.wait();
    }
}

/// One worker's program, unchanged, serves the runner that its variables name (worker §5).
///
/// Scenario: a server of the local runner, then one of the Temporal runner; in each, the workflow of `refunds` is deployed with the manifests that the example program `refunds_worker` writes, and a run of an order started; the program is started with that server's variables alone, no runner's for the local one; the run is read until it completes; the program is sent `SIGTERM`.
///
/// Expected behavior:
/// - each run completes, with a refund of the order `o1` that names the job's key;
/// - the program ends with status 0 at the signal, on each.
#[test]
fn a_worker_s_program_serves_the_runner_that_its_variables_name() {
    let program = example("refunds_worker", "kinegraph");
    let written = Command::new(&program).arg("--manifests").output().unwrap();
    let lock: Value = serde_json::from_slice(&written.stdout).unwrap();
    let document: Value = serde_json::from_str(DOCUMENT).unwrap();
    for told in [Told::Local, Told::Temporal] {
        let served = Served::by(told, &folder(&format!("one-program-{told:?}")));
        served.deployed_with(std::slice::from_ref(&document), &lock);
        let run = served.started("refunds");
        let mut running = Program(
            Command::new(&program)
                .env_clear()
                .envs(served.variables.iter().map(|(name, value)| (name, value)))
                .stdin(Stdio::null())
                .spawn()
                .unwrap(),
        );

        let record = served.come_to(&run, "completed");
        let sent = Command::new("kill")
            .args(["-TERM", &running.0.id().to_string()])
            .status()
            .unwrap();
        let mut status = None;
        within(PATIENCE, || {
            status = running.0.try_wait().unwrap();
            status.is_some()
        });

        let refund = record["run"]["output"]["refund_id"].as_str().unwrap();
        let key = refund.strip_prefix("o1-").unwrap_or_default();
        assert!(!key.is_empty(), "{told:?}: {refund}");
        assert!(sent.success(), "{told:?}");
        assert_eq!(status.and_then(|status| status.code()), Some(0), "{told:?}");
    }
}

/// What a kind's code gives is the same on either runner, field for field (Temporal runner §11, E5). What is withheld of a secret is held in the library's own tests.
///
/// Scenario: a server of the local runner, then one of the Temporal runner; in each, a workflow of `shop.echo@1` and one of `shop.close@1` are deployed, each given an order, and a run of each started; one worker carries both kinds, told that server's variables, and is stopped once both runs have ended.
///
/// Expected behavior:
/// - on each runner, the first run completes, with the result that the kind's code gave;
/// - on each, the second run fails with its one attempt's failure: the error type, the message, the details, that it may be tried again, and the wait of five seconds;
/// - the worker ends with no error at its stop.
#[test]
fn a_kind_s_result_and_its_failure_are_the_same_on_either_runner() {
    for told in [Told::Local, Told::Temporal] {
        let served = Served::by(told, &folder(&format!("same-code-{told:?}")));
        let worker = Worker::default().carry(echo()).carry(close());
        let documents = [
            calling("echoes", "shop.echo@1", LONG),
            calling("closes", "shop.close@1", LONG),
        ];
        served.deployed(&documents, &worker);
        let runs = ["echoes", "closes"].map(|name| served.started(name));

        let working = served.worked(worker);
        let echoed = served.come_to(&runs[0], "completed");
        let closed = served.come_to(&runs[1], "failed");
        let ended = working.stopped();

        let tokens = echoed["tokens"].as_array().unwrap();
        let given = (tokens.iter()).find(|token| token["node"] == "call");
        assert_eq!(
            given.map(|token| &token["payload"]),
            Some(&json!({"words": "o1 is served"})),
            "{told:?}: {echoed}"
        );
        let failure = json!({
            "type": "shop.closed",
            "message": "closed for o1 until nine",
            "details": {"opens_at": "09:00"},
            "retryable": true,
            "retry_after_seconds": 5.0,
        });
        assert_eq!(failures(&closed), [failure], "{told:?}: {closed}");
        assert!(ended.is_ok(), "{told:?}: {ended:?}");
    }
}

/// The stop of the one worker ends its serving on Temporal, and the work in hand settles nothing (Temporal runner §11, E6).
///
/// Scenario: a server of the Temporal runner; a workflow of `shop.wait@1`, whose node states a `timeout_seconds` of 15, is deployed and a run of it started; a worker whose work never ends is stopped once the work has begun; then the run is read until it has failed.
///
/// Expected behavior:
/// - the worker ends with no error;
/// - the run is still open once the worker has ended, and then fails with one attempt, ended as `attempt.timed_out` by its limit: the worker gave no result and no failure for it.
#[test]
fn a_stop_ends_the_worker_on_temporal_and_settles_nothing() {
    let served = Served::by(Told::Temporal, &folder("stopped-on-temporal"));
    let begun = Arc::new(AtomicBool::new(false));
    let worker = Worker::default().carry(wait(&begun));
    served.deployed(&[calling("waits", "shop.wait@1", 15)], &worker);
    let run = served.started("waits");

    let working = served.worked(worker);
    assert!(within(PATIENCE, || begun.load(Ordering::Relaxed)));
    let ended = working.stopped();
    let left = read(served.address, &json!({"run": run})).1;
    let record = served.come_to(&run, "failed");

    assert!(ended.is_ok(), "{ended:?}");
    assert_eq!(left["run"]["status"], "running", "{left}");
    let failures = failures(&record);
    assert_eq!(failures.len(), 1, "{record}");
    assert_eq!(failures[0]["type"], "attempt.timed_out", "{record}");
}

/// Work past its attempt's limit settles nothing, and the worker goes on (worker §4).
///
/// Scenario: a server of the Temporal runner; a workflow of `shop.wait@1`, whose node states a `timeout_seconds` of 2, and one of `shop.echo@1` are deployed; a worker of one slot carries both kinds; a run of the first is started, and once it has failed, one of the second.
///
/// Expected behavior:
/// - the first run fails with one attempt, ended as `attempt.timed_out`;
/// - the second completes, so the slot of the first was given back.
#[test]
fn work_past_its_limit_on_temporal_is_ended_and_the_worker_goes_on() {
    let served = Served::by(Told::Temporal, &folder("limited-on-temporal"));
    let begun = Arc::new(AtomicBool::new(false));
    let worker = Worker::default().carry(wait(&begun)).carry(echo());
    let documents = [
        calling("waits", "shop.wait@1", 2),
        calling("echoes", "shop.echo@1", LONG),
    ];
    served.deployed(&documents, &worker);
    let working = served.worked(worker);

    let record = served.come_to(&served.started("waits"), "failed");
    served.come_to(&served.started("echoes"), "completed");
    let ended = working.stopped();

    assert!(begun.load(Ordering::Relaxed));
    let failures = failures(&record);
    assert_eq!(failures.len(), 1, "{record}");
    assert_eq!(failures[0]["type"], "attempt.timed_out", "{record}");
    assert!(ended.is_ok(), "{ended:?}");
}

/// A job of a kind that the worker on its queue does not carry is settled as `attempt.no_worker`, and is no failure of a kind's code (Temporal runner §11, E8).
///
/// Scenario: a server of the Temporal runner; a workflow of `shop.echo@1` is deployed and a run of it started; the worker that serves the queue of `shop` carries `shop.close@1` alone.
///
/// Expected behavior:
/// - the run fails, its one attempt ended as `attempt.no_worker`, long before its `timeout_seconds`.
#[test]
fn a_job_of_a_kind_that_the_worker_does_not_carry_is_settled_as_no_worker() {
    let served = Served::by(Told::Temporal, &folder("not-carried-on-temporal"));
    let documents = [calling("echoes", "shop.echo@1", LONG)];
    served.deployed(&documents, &Worker::default().carry(echo()));
    let run = served.started("echoes");

    let working = served.worked(Worker::default().carry(close()));
    let record = served.come_to(&run, "failed");
    let ended = working.stopped();

    let failures = failures(&record);
    assert_eq!(failures.len(), 1, "{record}");
    assert_eq!(failures[0]["type"], "attempt.no_worker", "{record}");
    assert!(ended.is_ok(), "{ended:?}");
}

/// Returns when Temporal last had a heartbeat of the activity that the run `run` of `shop` waits for, as the pinned `temporal` says it, or null where it had none.
fn heartbeat(temporal: &DevProcess, run: &Value) -> Value {
    let id = format!("shop/{}", run.as_str().unwrap());
    let said = Command::new(TEMPORAL)
        .args(["workflow", "describe", "--output", "json"])
        .args(["--address", &temporal.address(), "--workflow-id", &id])
        .env_clear()
        .output()
        .unwrap();
    let described: Value = serde_json::from_slice(&said.stdout).unwrap_or_default();
    described["pendingActivities"][0]["lastHeartbeatTime"].clone()
}

/// The work of a worker on Temporal sends heartbeats while it runs, at least every 30 seconds (Temporal runner §11, E7).
///
/// Scenario: a server of the Temporal runner; a run of `shop.wait@1` is started, and its work begins at a worker of the library's own pace; Temporal is asked for the last heartbeat of the run's activity until it has one, and then until it has a later one, each within 30 seconds.
///
/// Expected behavior:
/// - Temporal has a heartbeat, and then a later one.
#[test]
fn a_worker_s_heartbeats_reach_temporal_while_its_work_runs() {
    let served = Served::by(Told::Temporal, &folder("beaten-on-temporal"));
    let temporal = served.temporal.as_ref().unwrap();
    let begun = Arc::new(AtomicBool::new(false));
    let worker = Worker::default().carry(wait(&begun));
    served.deployed(&[calling("waits", "shop.wait@1", LONG)], &worker);
    let run = served.started("waits");

    let working = served.worked(worker);
    assert!(within(PATIENCE, || begun.load(Ordering::Relaxed)));
    let (mut first, mut second) = (Value::Null, Value::Null);
    let had = within(PATIENCE, || {
        first = heartbeat(temporal, &run);
        !first.is_null()
    });
    let again = within(PATIENCE, || {
        second = heartbeat(temporal, &run);
        !second.is_null() && second != first
    });
    let ended = working.stopped();

    assert!(had && again, "{first} then {second}");
    assert!(ended.is_ok(), "{ended:?}");
}

/// An error of Temporal's library ends the one worker, which gives it back (worker §5).
///
/// Scenario: a server of the Temporal runner over a development server; a worker is told its address and a Temporal namespace that it does not hold, and is given no stop.
///
/// Expected behavior:
/// - the worker ends of itself with [`NotRun::Ended`], whose text says that Temporal's worker was not made or was ended, and the library's words.
#[test]
fn a_temporal_namespace_that_is_not_held_ends_the_one_worker() {
    let temporal = DevProcess::listening();
    let variables = [
        ("KINEGRAPH_RUNNER_KIND", "temporal".to_owned()),
        ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", temporal.address()),
        ("KINEGRAPH_RUNNER_TEMPORAL_NAMESPACE", "absent".to_owned()),
    ];
    let told = variables.map(|(name, value)| (OsString::from(name), OsString::from(value)));
    let halt = Arc::new(AtomicBool::new(false));
    let worker = Worker::default().carry(echo());
    let thread = working(worker, HashMap::from(told), Arc::clone(&halt));

    let ended = Working { thread, halt }.ended();

    let Err(NotRun::Ended(said)) = ended else {
        panic!("the worker ended otherwise: {ended:?}");
    };
    assert!(
        said.contains("Temporal") && said.contains("absent"),
        "{said}"
    );
}
