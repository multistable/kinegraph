// SPDX-License-Identifier: Apache-2.0
//! The work of a mounted process under this runner, which mounts no program of any kind (manifest §1): the step that asks for it records that the attempt has no runner, at the clock's instant, over each store and however the server is ended, and no worker is handed it; and what the step asks for beside it goes on.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::pin::pin;

use at_once::at_once;
use kinegraph_runner::Case;
use runs::record::{Phase, Record, Status};
use runs::{Instant, Take};
use serde_json::json;

use crate::driver::go_on;
use crate::ended::{ended_at, server_of, up_to, writes_of};
use crate::kept::Over;
use crate::limits::after;
use crate::plants::{Ending, Method};
use crate::{AT, Server, case, instant, on_one_thread, revision, shop};

/// A start, and then `pack`, of the mounted process `shop.pack@1`.
const PACKED: &str = r#"{
  "kinegraph": 1,
  "name": "packed",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "pack", "kind": "shop.pack@1"}
  ],
  "edges": [{"from": "start", "to": "pack"}]
}"#;

/// A start, and after it at once `pack`, of the mounted process `shop.pack@1`; `refund`, of the effect `shop.refund@1`, whose attempt waits 60 seconds for a worker; and `pause`, a wait of 90 seconds; in that order in its nodes and in its edges.
const BESIDE: &str = r#"{
  "kinegraph": 1,
  "name": "beside",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "pack", "kind": "shop.pack@1"},
    {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}, "timeout_seconds": 60},
    {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 90}}
  ],
  "edges": [
    {"from": "start", "to": "pack"},
    {"from": "start", "to": "refund"},
    {"from": "start", "to": "pause"}
  ]
}"#;

/// The manifest of the effect `shop.refund@1`, as the runners' suite has it.
const REFUND: &str = include_str!("../../../../../ports/runner/cases/shop.refund.json");

/// The manifest of the mounted process `shop.pack@1`, which closes on `packed` and gives an attempt 20 seconds.
const PACK: &str = r#"{
  "manifest": 1,
  "kind": "shop.pack",
  "version": "1",
  "shape": "process",
  "description": "Pack an order.",
  "config": {"type": "object", "additionalProperties": false},
  "ports": {"packed": {"closes": true, "schema": {"type": "object"}}},
  "runner": "temporal",
  "timeout_seconds": 20
}"#;

/// Returns the case of [`PACKED`], which settles no attempt.
fn packed() -> Case {
    Case {
        name: "packed",
        document: PACKED,
        manifests: &[PACK],
        event: json!({}),
        settlements: BTreeMap::new(),
        // It is that of `thin_big`, which is not true of it, and which nothing here reads.
        expected: case("thin_big").expected,
    }
}

/// Returns the case of [`BESIDE`], whose first attempt at `refund` a worker settles with a result, as the runners' case `thin_big` settles its own.
fn beside() -> Case {
    Case {
        name: "beside",
        document: BESIDE,
        manifests: &[PACK, REFUND],
        event: json!({}),
        // Its settlements are those of `thin_big`, and so is what it expects, which is not true of it, and which nothing here reads.
        ..case("thin_big")
    }
}

/// Asserts that `record`, of a run of [`packed`] or of [`beside`], says that the run failed at `run_ended` since `pack` closed on `failed` with no edge to answer it, and that the one attempt at `pack`, handed to nobody, failed as `attempt.no_runner` at `settled`.
fn failed_with_no_runner(record: &Record, settled: Instant, run_ended: Instant, at: &str) {
    let Status::Failed { error, ended_at } = &record.run.status else {
        panic!("{at}: {:?}", record.run.status);
    };
    assert_eq!(
        (error.error_type.0.as_str(), *ended_at),
        ("run.unanswered_failure", run_ended),
        "{at}"
    );
    let pack = (record.firings.iter()).find(|firing| firing.node.0 == "pack");
    let work = pack.and_then(|pack| pack.work.as_ref()).unwrap();
    let attempts: Vec<_> = (work.attempts.iter())
        .map(|attempt| {
            let failure = attempt.failure.as_ref().map(|failure| {
                let error_type = failure.error.error_type.0.as_str();
                (error_type, failure.retryable)
            });
            (
                attempt.attempt,
                &attempt.worker,
                attempt.handed_out_at,
                attempt.ended_at,
                failure,
            )
        })
        .collect();
    let no_runner = Some(("attempt.no_runner", false));
    assert_eq!(
        attempts,
        [(NonZeroU32::MIN, &None, None, Some(settled), no_runner)],
        "{at}"
    );
}

/// Holds that a run of [`packed`] ends as [`failed_with_no_runner`] says, over the stores that `over` gives, with no server ended and with its first server ended at each write that the store keeps of it, before and after, and that its two occurrences are each taken once and in their order; and returns how many runs it started. The clock stands at the start's instant throughout.
pub(crate) fn ends_with_no_runner(over: &Over<'_>) -> i64 {
    let case = packed();
    let writes = writes_of(over, &case);
    assert_eq!(writes, [Method::Step, Method::Step]);
    let (mut started, start) = (1, instant(AT));
    let ends = (1..=2).flat_map(|at| [(at, Ending::Before), (at, Ending::After)]);
    for ending in std::iter::once(None).chain(ends.map(Some)) {
        let endings: Vec<_> = ending.into_iter().collect();
        let at = format!("{endings:?}");
        let (ran, taken) = ended_at(over, &case, &endings);
        started += 1;
        failed_with_no_runner(&ran.record, start, start, &at);
        assert_eq!(taken, up_to(2), "{at}");
    }
    started
}

/// A run that asks for the work of a mounted process fails, with that attempt failed as `attempt.no_runner`, recorded by the step that asked for it, however its server is ended (local §3, errors §3.1; J1, J2).
///
/// Scenario: a run of a start and `pack`, of the mounted process `shop.pack@1`, is driven to its end with no server ended, and once for each write that the store keeps of it and each of the two endings: its first server ended by force at that write, before the store keeps it or after it kept it and before it is answered, and a second server over the same store, with the first's clock.
///
/// Expected behavior:
/// - the store keeps two writes of the run, both steps, so no hand-out and no settlement recorded beside a step;
/// - each run fails with `run.unanswered_failure`, and the one attempt at `pack` holds `attempt.no_runner`, not retryable, with no worker and no hand-out, both at the start's instant;
/// - the steps that the store keeps take the run's occurrences 1 and 2, each once and in that order.
#[test]
fn a_run_whose_mounted_work_no_runner_does_fails_however_its_server_is_ended() {
    assert_eq!(ends_with_no_runner(&Over::Sqlite), 6);
}

/// The attempt at the work of a mounted process is settled at the instant of the clock of the server that makes the step, and not at that of the occurrence that the step takes (local §3).
///
/// Scenario: a run of a start and `pack` is started on a server that ends before its task makes a step; the clock is moved a minute on; and a second server starts over the store, and goes on until it is idle.
///
/// Expected behavior:
/// - the run has failed with `run.unanswered_failure`, and the attempt at `pack` with `attempt.no_runner`, both a minute after the run's start.
#[test]
fn a_mounted_attempt_is_settled_at_the_instant_of_the_clock() {
    let first = server_of(&Over::Sqlite, &packed());
    let later = after(first.now(), 60);
    on_one_thread(async {
        let (runner, task) = first.runner();
        let run = first.start(&runner, &packed()).await;
        drop(task);
        first.move_to(later);
        let second = first.again();
        let (runner, _task) = second.going();
        let _ = runner.idle().await.unwrap();
        failed_with_no_runner(&second.record(&run), later, later, "a minute late");
    });
}

/// What a step asks for after the work of a mounted process goes on: the task wakes for the limit of the attempt and for the timer that the step writes after the settlement, and the run takes what comes of each (local §2, §3).
///
/// Scenario: a run of a start and, after it at once and in this order, `pack`, an effect `refund`, whose attempt waits 60 seconds for a worker, and a wait `pause` of 90 seconds, is started, and goes on until the runner is idle; then a worker takes and settles the refund, and the clock is moved to each instant at which the runner wakes, until the run has ended.
///
/// Expected behavior:
/// - the runner first wakes 60 seconds after the start, at the limit of the refund's wait;
/// - the run fails with `run.unanswered_failure` 90 seconds after its start, once `pause` is over, with the attempt at `pack` settled as `attempt.no_runner` at the start's instant;
/// - `refund` and `pause` have each succeeded.
#[test]
fn what_a_step_asks_for_beside_a_mounted_attempt_goes_on() {
    let case = beside();
    let server = server_of(&Over::Sqlite, &case);
    let at = server.now();
    on_one_thread(async {
        let (runner, _task) = server.going();
        let run = server.start(&runner, &case).await;
        let wake = runner.idle().await.unwrap();
        assert_eq!(wake, Some(after(at, 60)));
        go_on(&server, &runner, &case, &run, &mut Vec::new())
            .await
            .unwrap();
        let record = server.record(&run);
        failed_with_no_runner(&record, at, after(at, 90), "beside");
        for node in ["refund", "pause"] {
            let firing = (record.firings.iter()).find(|firing| firing.node.0 == node);
            let phase = firing.map(|firing| &firing.phase);
            let succeeded = matches!(
                phase,
                Some(Phase::Succeeded {
                    ports: _,
                    started_at: _,
                    ended_at: _
                })
            );
            assert!(succeeded, "{node}: {phase:?}");
        }
    });
}

/// A worker that carries a mounted process's kind is handed nothing of a run that asks for that work, and the runner waits for nothing of it.
///
/// Scenario: a worker's `take` of `shop.pack@1` is held for a minute, longer than the 20 seconds that the kind gives an attempt; a run of a start and `pack`, of that kind, is started and goes on until the runner is idle; and the clock is moved a minute on.
///
/// Expected behavior:
/// - the run has ended while the `take` is held, and the runner next wakes at the end of that `take`'s wait, not at a limit of an attempt;
/// - the `take` is answered then, with no job; and so is one asked with no wait after it.
#[test]
fn a_worker_that_carries_a_mounted_kind_is_handed_nothing_of_it() {
    let server = Server::new();
    let case = packed();
    server.deployments.deploy(&shop(), &[revision(&case)]);
    let take = |wait: u8| -> Take {
        serde_json::from_value(json!({
            "protocol": 1,
            "name": "packs-1",
            "build": "4fc4313",
            "kinds": ["shop.pack@1"],
            "max_jobs": 10,
            "wait_seconds": wait,
        }))
        .unwrap()
    };
    on_one_thread(async {
        let (runner, _task) = server.going();
        let mut asked = pin!(runner.take(&shop(), &take(60)));
        let _ = runner.idle().await.unwrap();
        let run = server.start(&runner, &case).await;
        let wake = runner.idle().await.unwrap();
        failed_with_no_runner(
            &server.record(&run),
            instant(AT),
            instant(AT),
            "a take held",
        );
        assert!(at_once(asked.as_mut()).is_none());
        assert_eq!(wake, Some(after(instant(AT), 60)));
        server.move_to(after(instant(AT), 60));
        let _ = runner.idle().await.unwrap();
        let held = at_once(asked.as_mut()).unwrap().unwrap();
        let again = runner.take(&shop(), &take(0)).await.unwrap();
        assert_eq!((held.jobs.len(), again.jobs.len()), (0, 0));
    });
}
