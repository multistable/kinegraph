// SPDX-License-Identifier: Apache-2.0
//! What one worker of the Rust library does on a server of each runner (worker §5): the program and the kinds are the same, and the variables alone say which runner is served. And how a worker on Temporal asks on its queues, ends, sends its heartbeats, finds its secrets and answers a job of a kind that it does not carry, each read in the run's record, in Temporal by the pinned `temporal`, or of the work itself.
//!
//! Each server is in development, in a folder of the test's own, and a server of the Temporal runner stands over a development server of Temporal's that the test starts. Each worker but the program's runs on a runtime of its own, on a thread of its own, told by variables that the test gives.

pub(super) mod given;

use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sdk::{NotRun, Worker};
use serde_json::{Value, json};

use super::read;
use crate::built::example;
use crate::dev_process::DevProcess;
use crate::developing::DOCUMENT;
use crate::running::{PATIENCE, within};
use crate::shared::folder;
use given::{LONG, Served, Told, Working, calling, close, echo, failures, tell, wait};

/// The pinned `temporal`, as `cargo xtask doctor --install` puts it in `target/tools`.
pub(super) const TEMPORAL: &str = concat!(env!("CARGO_TARGET_TMPDIR"), "/../tools/bin/temporal");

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

/// A worker told `temporal` serves the Temporal runner with the kinds and the slots of its code: it asks on the queue of each namespace of its kinds, and holds as many attempts as it has slots on each, and no more (worker §5).
///
/// Scenario: a server of the Temporal runner; a workflow of `desk.wait@1` and one of `shop.wait@1` are deployed, and three runs of each started; one worker of two slots carries both kinds, whose work never ends, and is stopped once two works of each have begun; what has begun is counted once more after the stop.
///
/// Expected behavior:
/// - two works of each kind begin and no third, with none ended, so the worker holds two attempts of each queue at once;
/// - the worker ends with no error at its stop.
#[test]
fn a_worker_told_temporal_serves_the_temporal_runner() {
    let served = Served::by(Told::Temporal, &folder("two-queues-of-two-slots"));
    let begun = [(); 2].map(|()| Arc::new(AtomicUsize::new(0)));
    let worker = Worker::default()
        .max_jobs(2)
        .carry(wait("desk.wait@1", &begun[0]))
        .carry(wait("shop.wait@1", &begun[1]));
    let documents = [
        calling("at-the-desk", "desk.wait@1", LONG),
        calling("in-the-shop", "shop.wait@1", LONG),
    ];
    served.deployed(&documents, &worker);
    for workflow in ["at-the-desk", "in-the-shop"] {
        for _run in 0..3 {
            served.started(workflow);
        }
    }
    let counted = || begun.each_ref().map(|begun| begun.load(Ordering::Relaxed));

    let working = served.worked(worker);
    within(PATIENCE, || counted() == [2, 2]);
    let ended = working.stopped();
    // A job that reaches the worker as it stops is given no work, so a third work began while the two before it were held.
    let held = counted();

    assert_eq!(held, [2, 2]);
    assert!(ended.is_ok(), "{ended:?}");
}

/// Returns what a job of `shop.tell@1`, whose key is the secret `desk`, gives on the queue `shop` of `temporal`: the pinned `temporal` asks for it as an activity of its own, which Temporal hands over as it hands a run's.
fn told_by_the_desk(temporal: &DevProcess) -> Value {
    let job = json!({
        "key": "k1",
        "attempt": 1,
        "kind": "shop.tell",
        "version": "1",
        "run": "r1",
        "node": "call",
        "tag": "t1",
        "space": "shop",
        "given": {"config": {"key": null}},
        "secrets": [{"name": "desk", "at": "/key"}],
        "trace": format!("00-{}-{}-01", "1".repeat(32), "2".repeat(16)),
    });
    let given = Command::new(TEMPORAL)
        .args(["activity", "execute", "--output", "json"])
        .args(["--address", &temporal.address(), "--activity-id", "a1"])
        .args(["--type", "shop.tell@1", "--task-queue", "shop"])
        .args(["--schedule-to-close-timeout", "30s"])
        .args(["--retry-maximum-attempts", "1"])
        .args(["--input", &job.to_string()])
        .env_clear()
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&given.stdout).into_owned();
    serde_json::from_str(&said).unwrap_or(Value::String(said))
}

/// A worker on Temporal finds its secrets under the folder that `KINEGRAPH_SECRETS` names, and withholds them from what crosses (worker §2, Temporal runner §11, E5).
///
/// Scenario: Temporal's development server alone; a worker of `shop.tell@1`, which gives the desk's key back, is told a folder that holds the secret `desk` of the space `shop`; a job of the kind whose key is that secret is asked for on the queue of `shop`, since no run of this build reads a secret; and the worker is stopped once the job has ended.
///
/// Expected behavior:
/// - the job completes, and its result, as Temporal holds it, says `[withheld]` where the key stood;
/// - the worker ends with no error at its stop.
#[test]
fn a_worker_on_temporal_finds_its_secrets_and_withholds_them() {
    let secrets = folder("secrets-on-temporal");
    std::fs::create_dir(secrets.join("shop")).unwrap();
    std::fs::write(secrets.join("shop/desk"), "invented-key").unwrap();
    let temporal = DevProcess::listening();
    let variables = [
        ("KINEGRAPH_RUNNER_KIND", "temporal".to_owned()),
        ("KINEGRAPH_RUNNER_TEMPORAL_ADDRESS", temporal.address()),
        ("KINEGRAPH_SECRETS", secrets.to_str().unwrap().to_owned()),
    ];

    let working = Working::told(Worker::default().carry(tell()), &variables);
    let given = told_by_the_desk(&temporal);
    let ended = working.stopped();

    assert_eq!(given["status"], "COMPLETED", "{given}");
    assert_eq!(given["result"], json!({"words": "[withheld]"}), "{given}");
    assert!(ended.is_ok(), "{ended:?}");
}

/// The stop of the one worker ends its serving on Temporal, and the work in hand settles nothing (Temporal runner §11, E6).
///
/// Scenario: a server of the Temporal runner; a workflow of `shop.wait@1`, whose node states a `timeout_seconds` of 15, is deployed and a run of it started; a worker whose work never ends is stopped once the work has begun and the run's record says that it is running, which its first step's write says after the step asked for the work; then the run is read until it has failed.
///
/// Expected behavior:
/// - the worker ends with no error;
/// - the run is still open once the worker has ended, and then fails with one attempt, ended as `attempt.timed_out` by its limit: the worker gave no result and no failure for it.
#[test]
fn a_stop_ends_the_worker_on_temporal_and_settles_nothing() {
    let served = Served::by(Told::Temporal, &folder("stopped-on-temporal"));
    let begun = Arc::new(AtomicUsize::new(0));
    let worker = Worker::default().carry(wait("shop.wait@1", &begun));
    served.deployed(&[calling("waits", "shop.wait@1", 15)], &worker);
    let run = served.started("waits");

    let working = served.worked(worker);
    assert!(within(PATIENCE, || begun.load(Ordering::Relaxed) == 1));
    served.come_to(&run, "running");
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
    let begun = Arc::new(AtomicUsize::new(0));
    let worker = Worker::default()
        .carry(wait("shop.wait@1", &begun))
        .carry(echo());
    let documents = [
        calling("waits", "shop.wait@1", 2),
        calling("echoes", "shop.echo@1", LONG),
    ];
    served.deployed(&documents, &worker);
    let working = served.worked(worker);

    let record = served.come_to(&served.started("waits"), "failed");
    served.come_to(&served.started("echoes"), "completed");
    let ended = working.stopped();

    assert_eq!(begun.load(Ordering::Relaxed), 1);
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
    let begun = Arc::new(AtomicUsize::new(0));
    let worker = Worker::default().carry(wait("shop.wait@1", &begun));
    served.deployed(&[calling("waits", "shop.wait@1", LONG)], &worker);
    let run = served.started("waits");

    let working = served.worked(worker);
    assert!(within(PATIENCE, || begun.load(Ordering::Relaxed) == 1));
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

    let ended = Working::told(Worker::default().carry(echo()), &variables).ended();

    let Err(NotRun::Ended(said)) = ended else {
        panic!("the worker ended otherwise: {ended:?}");
    };
    assert!(
        said.contains("Temporal") && said.contains("absent"),
        "{said}"
    );
}
