// SPDX-License-Identifier: Apache-2.0
//! What the tests of the one worker give, and those of `once_on_temporal.rs` beside them: a server of either runner, with what its workers are told, a worker that serves on a thread of its own, the kinds of the shop that it carries, and the workflows that call them.

use std::collections::HashMap;
use std::ffi::OsString;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use schemars::JsonSchema;
use sdk::{Effect, Failed, Job, NotRun, Retryable, StatedFailure, Worker, effect};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::super::on_temporal::ready_on;
use super::super::{read, working};
use crate::dev_process::{DevProcess, NAMESPACE};
use crate::running::{DEVELOPMENT, PATIENCE, Running, posted, within};

/// A `timeout_seconds` that no test reaches.
pub(super) const LONG: u64 = 3600;

/// The runners, of each of which a test starts a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::serving) enum Told {
    /// The local runner, by a worker told no runner.
    Local,
    /// The Temporal runner.
    Temporal,
}

/// A server of one runner, with what a worker of it is told, and the Temporal that it stands over, where it does.
pub(in crate::serving) struct Served {
    /// The server.
    _running: Running,
    /// Where it is reached.
    pub(super) address: SocketAddr,
    /// The variables of its workers.
    pub(in crate::serving) variables: Vec<(&'static str, String)>,
    /// Temporal's development server.
    pub(in crate::serving) temporal: Option<DevProcess>,
}

impl Served {
    /// Starts a server of the runner `told` in the folder `at`.
    pub(in crate::serving) fn by(told: Told, at: &Path) -> Self {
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
    pub(in crate::serving) fn worked(&self, worker: Worker) -> Working {
        Working::told(worker, &self.variables)
    }

    /// Deploys the workflows of `documents` in `shop` with the manifests of the kinds that `worker` carries.
    pub(in crate::serving) fn deployed(&self, documents: &[Value], worker: &Worker) {
        let lock: Value = serde_json::from_str(&worker.lock_file().unwrap()).unwrap();
        self.deployed_with(documents, &lock);
    }

    /// Deploys the workflows of `documents` in `shop` with the manifests of `lock`, a lock file.
    pub(super) fn deployed_with(&self, documents: &[Value], lock: &Value) {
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
    pub(in crate::serving) fn started(&self, name: &str) -> Value {
        let start = json!({"workflow": name, "event": {"order_id": "o1"}}).to_string();
        let started = posted(self.address, "runs/start", "", start.as_bytes()).json();
        assert_eq!(started["verdict"], "started", "{started}");
        started["run"].clone()
    }

    /// Returns the record of `run` once its status is `status`; fails where it is not within the tests' patience.
    pub(in crate::serving) fn come_to(&self, run: &Value, status: &str) -> Value {
        let mut record = Value::Null;
        let came = within(PATIENCE, || {
            record = read(self.address, &json!({"run": run})).1;
            record["run"]["status"] == status
        });
        assert!(came, "the run is not {status}: {record}");
        record
    }
}

/// Returns `variables` as a worker takes them.
pub(in crate::serving) fn told(variables: &[(&str, String)]) -> HashMap<OsString, OsString> {
    (variables.iter())
        .map(|(name, value)| (OsString::from(name), OsString::from(value)))
        .collect()
}

/// A worker that serves on a thread of its own.
pub(in crate::serving) struct Working {
    /// Its thread, which gives what its `serve` gave.
    thread: JoinHandle<Result<(), NotRun>>,
    /// What stops it.
    halt: Arc<AtomicBool>,
}

impl Working {
    /// Starts `worker`, told by `variables`.
    pub(super) fn told(worker: Worker, variables: &[(&str, String)]) -> Self {
        let halt = Arc::new(AtomicBool::new(false));
        Self {
            thread: working(worker, told(variables), Arc::clone(&halt)),
            halt,
        }
    }

    /// Stops the worker, and returns what its `serve` gave; fails where it does not end within the tests' patience.
    pub(in crate::serving) fn stopped(self) -> Result<(), NotRun> {
        self.halt.store(true, Ordering::Relaxed);
        self.ended()
    }

    /// Returns what the worker's `serve` gave once it ends of itself; fails where it does not within the tests' patience.
    pub(super) fn ended(self) -> Result<(), NotRun> {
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
pub(in crate::serving) struct Order {
    /// The order.
    #[schemars(transform = kinegraph_sdk::takes::expression)]
    order_id: String,
}

/// What a call to the desk takes that is let in by a key: the key, which takes a secret.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Keyed {
    /// The desk's key.
    #[schemars(transform = kinegraph_sdk::takes::secret)]
    key: String,
}

/// What the desk says.
#[derive(Serialize, JsonSchema)]
pub(in crate::serving) struct Said {
    /// Its words.
    pub(in crate::serving) words: String,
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

/// Returns the kind `name`, whose handler is `handler`, with one example.
pub(in crate::serving) fn kind<F, W>(name: &str, handler: F) -> Effect<Order, Said>
where
    F: Fn(Job, Order) -> W + Send + Sync + 'static,
    W: Future<Output = Result<Said, Failed>> + Send + 'static,
{
    let order_id = "o1".to_owned();
    let words = "o1".to_owned();
    effect(name, "Call the desk for an order.", handler).example(Order { order_id }, Said { words })
}

/// Returns `shop.echo@1`, which gives the order back in the desk's words.
pub(super) fn echo() -> Effect<Order, Said> {
    kind("shop.echo@1", async |_job, config: Order| {
        let words = format!("{} is served", config.order_id);
        Ok(Said { words })
    })
}

/// Returns `shop.close@1`, which finds the desk closed, says when it opens, and asks for a wait.
pub(super) fn close() -> Effect<Order, Said> {
    let closed = async |_job, config: Order| {
        let message = format!("closed for {} until nine", config.order_id);
        let opens_at = "09:00".to_owned();
        Err(CLOSED
            .failed_with(message, Retryable::Yes, &Window { opens_at })
            .retry_after(Duration::from_secs(5)))
    };
    kind("shop.close@1", closed).failure(&CLOSED)
}

/// Returns the kind `name`, whose work counts by `begun` that it began, and then never ends.
pub(super) fn wait(name: &str, begun: &Arc<AtomicUsize>) -> Effect<Order, Said> {
    let begun = Arc::clone(begun);
    kind(name, move |_job, _config| {
        begun.fetch_add(1, Ordering::Relaxed);
        std::future::pending()
    })
}

/// Returns `shop.tell@1`, which gives the desk's key back.
pub(super) fn tell() -> Effect<Keyed, Said> {
    let key = "invented".to_owned();
    let words = "o1".to_owned();
    let tells = async |_job, config: Keyed| Ok(Said { words: config.key });
    effect("shop.tell@1", "Ask the desk for its key.", tells).example(Keyed { key }, Said { words })
}

/// Returns a workflow of one node, `call`, of the kind `kind`, given the order of the run's input, whose `timeout_seconds` is `timeout`, and which is tried once.
pub(super) fn calling(name: &str, kind: &str, timeout: u64) -> Value {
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
pub(super) fn failures(record: &Value) -> Vec<Value> {
    let firings = record["firings"].as_array().unwrap();
    let call = (firings.iter())
        .find(|firing| firing["node"] == "call")
        .unwrap();
    (call["attempts"].as_array().unwrap().iter())
        .map(|attempt| attempt["failure"].clone())
        .collect()
}
