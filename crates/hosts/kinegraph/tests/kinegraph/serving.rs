// SPDX-License-Identifier: Apache-2.0
//! A server that the built program runs serves a workflow from its deployment to its end, over HTTP alone: deployed, started, worked by a worker of the Rust library and read, each read held where it waits; `/readyz` is judged by the server's phase first; and a `take` held open does not keep a stopped server.
//!
//! A server of the Temporal runner is `on_temporal.rs`'s, what one worker does on a server of each runner is `by_one_worker.rs`'s, and what a server of the Temporal runner does once, though its workers are stopped or a start comes twice, is `once_on_temporal.rs`'s.
//!
//! Each server is in development, in a folder of the test's own, where it makes its store. The worker carries the kind of the library's tests, `shop.refund@1`, included by its path, and runs on a runtime of its own, on a thread of its own.

mod by_one_worker;
pub(crate) mod on_temporal;
mod once_on_temporal;

use std::collections::HashMap;
use std::ffi::OsString;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use sdk::{NotRun, Worker};
use serde_json::{Value, json};

use crate::running::{
    DEVELOPMENT, END, PATIENCE, Running, answered, call, got, opened, posted, request, sent, take,
    thin, within,
};
use crate::shared::folder;
use crate::shop::refund;

/// How long a held call of the tests waits for a change: a minute, past the tests' patience, so that one answered within that patience was woken.
const A_MINUTE: u64 = 60;

/// How long the test waits between two looks at a worker's stop.
const LOOK: Duration = Duration::from_millis(10);

/// Returns what `/v1/spaces/shop/runs/read` of `body` answers at `address`, read as JSON, once the server answers.
///
/// # Panics
///
/// Where no answer comes within the tests' patience: a read held for [`A_MINUTE`] is answered within it only where something wakes it.
fn read(address: SocketAddr, body: &Value) -> (u16, Value) {
    let path = "POST /v1/spaces/shop/runs/read";
    let answer = sent(address, path, "", body.to_string().as_bytes());
    (answer.status, answer.json())
}

/// Returns a thread on which `worker`, of the Rust library, serves as `variables` tell it, on a runtime of its own, until `halt` holds, and gives what its `serve` gave.
fn working(
    worker: Worker,
    variables: HashMap<OsString, OsString>,
    halt: Arc<AtomicBool>,
) -> JoinHandle<Result<(), NotRun>> {
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(worker.serve(&variables, stop(halt)))
    })
}

/// Returns whether `run` at `address` comes to be `completed` within the tests' patience, each read waiting 20 seconds for a change, and its record as last read.
pub(crate) fn completed(address: SocketAddr, run: &Value) -> (bool, Value) {
    let mut record = Value::Null;
    let completed = within(PATIENCE, || {
        let after = record["number"].as_u64().unwrap_or(1);
        let _changed = read(
            address,
            &json!({"run": run, "after": after, "wait_seconds": 20}),
        );
        record = read(address, &json!({"run": run})).1;
        record["run"]["status"] == "completed"
    });
    (completed, record)
}

/// Ends once `halt` holds, looked at every few milliseconds.
async fn stop(halt: Arc<AtomicBool>) {
    while !halt.load(Ordering::Relaxed) {
        tokio::time::sleep(LOOK).await;
    }
}

/// A workflow is deployed, started, worked and read over HTTP alone, and a read that waits is held until the run changes: the hand-out of the attempt to the worker's `take` wakes it, and what the worker settles reaches the run, which completes; and the server, stopped by `SIGTERM`, says that it is not ready while it serves on, and ends.
///
/// The held read is woken only where the server holds it before the worker takes the attempt, since the hand-out is what moves the record past the read's `after`. So the read is written on the test's own thread before the worker starts, and a later read on a connection of its own is answered before the worker starts: that rests on the server's one thread, which takes connections in the order in which they come and reads each request as it takes it, so the held read is read and held before the later read is answered.
///
/// Scenario: a server in development; over HTTP, the thin workflow, whose refund is given 500 cents and states a `timeout_seconds` of a day, is deployed in `shop` with the manifests of a worker that carries `shop.refund@1`, and started with an order of 500 cents; it is read until its record's number is past 1; a read past that number, which waits a minute, is written on the test's own thread, and a later read is answered; then its answer is awaited on a thread of its own, and the worker serves the server's `shop` from another; the run is read, each read waiting 20 seconds for a change, until it completes; the worker is stopped, then the server is sent `SIGTERM`.
///
/// Expected behavior:
/// - the deployment is numbered 1, and the run is `started`;
/// - the later read gives the record at the held read's `after`: nothing moved it before the worker started;
/// - the held read is answered within the tests' patience, shorter than its wait, so it was woken: 200, with a record numbered past its `after`;
/// - within the tests' patience the run is `completed`, with the output that the document states, and its record holds the token that the `refund` emitted on `main`, with the receipt that the worker's handler gave: a `refund_id` that ends in the order, `/o1`;
/// - the worker ends with no error once it is stopped;
/// - after the signal, `/readyz` comes to be 503; the server ends with 0, its last line `end`.
#[test]
fn a_workflow_is_deployed_started_worked_and_read_over_http() {
    let at = folder("serving-proof");
    let (mut running, address) = Running::ready_in(&at, &DEVELOPMENT);
    let lock: Value =
        serde_json::from_str(&Worker::default().carry(refund()).lock_file().unwrap()).unwrap();
    let deployment = json!({
        "workflows": [{"document": thin(&json!({"cents": 500}))}],
        "manifests": lock["kinds"],
    });
    let deployed = posted(
        address,
        "releases/deploy",
        "",
        deployment.to_string().as_bytes(),
    );
    let start = json!({"workflow": "thin", "event": {"cents": 500}});
    let started = posted(address, "runs/start", "", start.to_string().as_bytes()).json();
    let run = started["run"].clone();
    let mut number = 1;
    let stepped = within(PATIENCE, || {
        number = read(address, &json!({"run": run})).1["number"]
            .as_u64()
            .unwrap();
        number > 1
    });
    let waits = json!({"run": run, "after": number, "wait_seconds": A_MINUTE});
    let path = "POST /v1/spaces/shop/runs/read";
    let waiting = opened(
        address,
        &request(address, path, "", waits.to_string().as_bytes()),
    );
    let later = read(address, &json!({"run": run})).1;
    let held = std::thread::spawn(move || answered(waiting));
    let halt = Arc::new(AtomicBool::new(false));
    let carrying = (Worker::default().carry(refund()))
        .server(&format!("http://{address}"))
        .space("shop");
    let worked = working(carrying, HashMap::new(), Arc::clone(&halt));
    let held = held.join().unwrap();
    let (completed, record) = completed(address, &run);
    halt.store(true, Ordering::Relaxed);
    let worker_ended = worked.join().unwrap();
    running.signal("TERM");
    let unready = within(PATIENCE, || {
        call(address, "GET", "/readyz", b"").status == 503
    });
    let ended = running.ended(PATIENCE);

    assert_eq!(
        (deployed.status, &deployed.json()["number"]),
        (200, &json!(1))
    );
    assert_eq!(started["verdict"], "started");
    assert!(stepped, "the run's first step was not kept");
    assert_eq!(later["number"], json!(number), "{later}");
    assert_eq!(held.status, 200);
    assert!(
        held.json()["number"].as_u64().unwrap() > number,
        "{}",
        held.json()
    );
    assert!(completed, "{record}");
    assert_eq!(record["run"]["output"], json!({"done": true}));
    let tokens = record["tokens"].as_array().unwrap();
    let refunded = tokens
        .iter()
        .find(|token| token["node"] == "refund" && token["port"] == "main");
    let refund_id = refunded.and_then(|token| token["payload"]["refund_id"].as_str());
    assert!(
        refund_id.is_some_and(|id| id.len() > 3 && id.ends_with("/o1")),
        "{record}"
    );
    assert!(worker_ended.is_ok(), "{worker_ended:?}");
    assert!(unready);
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
    assert_eq!(running.rest().0.last().map(String::as_str), Some(END));
}

/// `/readyz` is judged by the server's phase first: it is 200 while the server serves, and from the signal to stop it is `unavailable` until the server ends, though the store is reached all along (API §2). What it is where the store is not reached, the route's own test holds, over a stand-in of the port, since only an adapter can make its store stop.
///
/// Scenario: a server in development is asked `/readyz`, then sent `SIGTERM`, and asked `/readyz` until its address refuses a connection.
///
/// Expected behavior:
/// - `/readyz` is 200 before the signal;
/// - after it, `/readyz` comes to be 503 `unavailable`, and is 503 `unavailable` at each later ask that it answers, until the address refuses a connection;
/// - the server ends with 0.
#[test]
fn readyz_is_unavailable_from_the_signal_to_stop_until_the_server_ends() {
    let (mut running, address) = Running::ready_in(&folder("serving-readyz"), &DEVELOPMENT);
    let ready = || got(address, "/readyz");

    let before = ready();
    running.signal("TERM");
    let mut asked = Vec::new();
    let refused = within(PATIENCE, || match ready() {
        Some(answer) => {
            asked.push((answer.status, answer.reason()));
            false
        }
        None => true,
    });
    let ended = running.ended(PATIENCE);

    let unavailable = (503, "unavailable".to_owned());
    let first = asked.iter().position(|answer| *answer == unavailable);
    assert_eq!(before.map(|answer| answer.status), Some(200));
    assert!(refused, "the address was still taking connections");
    assert!(first.is_some(), "{asked:?}");
    assert!(
        asked[first.unwrap_or_default()..]
            .iter()
            .all(|answer| *answer == unavailable),
        "{asked:?}"
    );
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
}

/// A `take` held open does not keep a server that `SIGTERM` stops: the drain ends it, as any other connection, though the `take` would wait a minute.
///
/// Scenario: a server in development, in whose `shop` no run was started, is sent a worker's `take` of `shop.refund@1` that waits a minute, which the test does not read; `/livez` is asked on a connection of its own, and the server is then sent `SIGTERM`.
///
/// Expected behavior:
/// - `/livez` is 200;
/// - the server ends with 0 within the tests' patience, which is shorter than the `take`'s wait.
#[test]
fn a_held_take_does_not_keep_a_stopped_server() {
    let (mut running, address) = Running::ready_in(&folder("serving-held-take"), &DEVELOPMENT);
    let path = "POST /v1/spaces/shop/runs/take";
    let body = take(A_MINUTE).to_string();
    let _taking = opened(address, &request(address, path, "", body.as_bytes()));
    let answered = call(address, "GET", "/livez", b"");

    running.signal("TERM");
    let ended = running.ended(PATIENCE);

    assert_eq!(answered.status, 200);
    assert_eq!(ended.and_then(|status| status.code()), Some(0));
}
