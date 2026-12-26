// SPDX-License-Identifier: Apache-2.0
//! The program on Temporal's development server: a run carried to its end through the runner, the server's worker and its two activities, over the ports' adapters in memory, gives what the runners' suite expects of its case.

use std::time::Duration;

use kinegraph_runs::record::Status;

use kinegraph_runner::{Runner, case};
use log::Level;
use serde_json::json;

use crate::kept_texts::kept;
use crate::said::{listen, said_with};
use crate::shop;
use crate::stored::Stored;
use crate::temporal::{carried, carried_over, expected, graphs};

/// The longest that a test of the program runs, its server's start counted.
const LIMIT: Duration = Duration::from_secs(60);

/// The wait of the thin workflow's small order.
const THIRTY_DAYS: Duration = Duration::from_hours(30 * 24);

/// A run of the thin workflow's small order waits 30 days on a timer of Temporal's, and ends once it fires, with time skipped.
///
/// Scenario: the case `thin_small` is started in `shop` through runs' start and the Temporal runner, its program is carried by the server's worker, and the server is asked to skip time for it.
///
/// Expected behavior:
/// - the program ends within the test's limit;
/// - the record that the store keeps gives what the runners' suite expects of the case;
/// - the run ended at least 30 days after it started.
///
/// It breaks where the program's timer is not set to the wait's instant, and where time is not skipped.
#[test]
fn a_run_that_waits_thirty_days_ends_once_its_timer_fires_with_time_skipped() {
    carried(LIMIT, |rig| async move {
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        rig.serving(
            &graphs,
            Box::pin(async {
                let run = rig.start(&case, &graphs).await;
                rig.skip_time(&run).await;
                rig.ended(&run).await;
                assert_eq!(rig.observed(&run).await, expected(&case));
                let record = rig.record(&run).await;
                let Status::Completed {
                    ended_at,
                    output: _,
                } = record.run.status
                else {
                    panic!("the run did not complete: {:?}", record.run.status);
                };
                assert!(ended_at >= record.run.started_at.later_by(THIRTY_DAYS));
            }),
        )
        .await;
    });
}

/// Two timers of one run fire in the order of their instants, and the program takes each as Temporal's library ends it.
///
/// Scenario: the case `two_waits`, whose waits of 60 and 30 seconds start at once, each followed by a wait of a second, is carried with time skipped.
///
/// Expected behavior:
/// - the record gives what the runners' suite expects of the case.
#[test]
fn two_waits_end_in_the_order_of_their_instants() {
    carried(LIMIT, |rig| async move {
        let case = case("two_waits").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        rig.serving(
            &graphs,
            Box::pin(async {
                let run = rig.start(&case, &graphs).await;
                rig.skip_time(&run).await;
                rig.ended(&run).await;
                assert_eq!(rig.observed(&run).await, expected(&case));
            }),
        )
        .await;
    });
}

/// A run whose worker stops while it waits is carried on by a worker whose map holds no graph, which loads the revision's graph and takes the run to its end.
///
/// Scenario: the case `thin_small` is carried until its first step's write is made, which sets its timer; its worker stops; a second worker, over an empty map of checked graphs, serves the server's queue, and time is skipped.
///
/// Expected behavior:
/// - the second worker's map holds no graph as it starts;
/// - the program ends, and the record gives what the runners' suite expects of the case.
///
/// It breaks where a program that does not find its graph in the map does not ask for it to be loaded: the task fails each time it is handed again, and the test does not end within its limit.
#[test]
fn a_run_is_carried_on_by_a_worker_whose_map_holds_no_graph() {
    carried(LIMIT, |rig| async move {
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let first = graphs();
        let run = rig
            .serving(
                &first,
                Box::pin(async {
                    let run = rig.start(&case, &first).await;
                    rig.store.made(2).await;
                    run
                }),
            )
            .await;
        let second = graphs();
        assert_eq!(second.held_graph(&shop(), &rig.revision(&run).await), None);
        rig.serving(
            &second,
            Box::pin(async {
                rig.skip_time(&run).await;
                rig.ended(&run).await;
            }),
        )
        .await;
        assert_eq!(rig.observed(&run).await, expected(&case));
    });
}

/// A write of the record that the store does not serve is made again by Temporal, and the run ends with the record of a run whose every write was served (record law R2).
///
/// Scenario: the store loses the first write of the record that reaches it, as the adapter in memory of `ports/kept-runs` answers with `Fault::Unavailable`; the case `thin_small` is carried with time skipped, and then a second run of it, whose every write is served.
///
/// Expected behavior:
/// - each run's record gives what the runners' suite expects of the case, and the two are numbered alike;
/// - the write numbered 2 reached the store three times: the first run's, lost and made again, and the second run's.
///
/// It breaks where the record's write answers as made a write that it did not make: the next write carries only what changed after it, and what the store keeps of the run cannot be read back as a record, its first step's parts missing.
#[test]
fn a_write_that_the_store_does_not_serve_is_made_again() {
    carried_over(Stored::losing(1), LIMIT, |rig| async move {
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        rig.serving(
            &graphs,
            Box::pin(async {
                let lost = rig.start(&case, &graphs).await;
                rig.skip_time(&lost).await;
                rig.ended(&lost).await;
                let served = rig.start(&case, &graphs).await;
                rig.skip_time(&served).await;
                rig.ended(&served).await;
                assert_eq!(rig.observed(&lost).await, expected(&case));
                assert_eq!(rig.observed(&served).await, expected(&case));
                assert_eq!(
                    rig.record(&lost).await.number,
                    rig.record(&served).await.number
                );
                let tried = rig.store.tried();
                assert_eq!(tried.iter().filter(|&&number| number == 2).count(), 3);
            }),
        )
        .await;
    });
}

/// A start carried out twice counts once: Temporal refuses a second program of the run's id, live or ended, and the runner answers that the run is carried out.
///
/// Scenario: the case `thin_small` is started, which carries it out once; it is carried out again while its program waits, and again once the program has ended.
///
/// Expected behavior:
/// - each carry-out answers that the run is carried out;
/// - the program's id names one execution throughout, the one that its start made;
/// - the record gives what the runners' suite expects of the case.
///
/// It breaks where the runner lets Temporal start a program of an id whose program has ended.
#[test]
fn a_start_carried_out_twice_counts_once() {
    carried(LIMIT, |rig| async move {
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        rig.serving(
            &graphs,
            Box::pin(async {
                let run = rig.start(&case, &graphs).await;
                let first = rig.execution(&run).await;
                rig.runner().carry_out(&shop(), &run).await.unwrap();
                assert_eq!(rig.execution(&run).await, first);
                rig.skip_time(&run).await;
                rig.ended(&run).await;
                rig.runner().carry_out(&shop(), &run).await.unwrap();
                assert_eq!(rig.execution(&run).await, first);
                assert_eq!(rig.observed(&run).await, expected(&case));
            }),
        )
        .await;
    });
}

/// A workflow of two waits that start at once, of 2 seconds and of 1 second, each followed by a transform, whose start asks for the longer wait's timer first.
const SHORT_WAITS: &str = r#"{
  "kinegraph": 1,
  "name": "short-waits",
  "nodes": [
    {"id": "start", "kind": "on_start@1"},
    {"id": "late", "kind": "wait@1", "with": {"duration_seconds": 2}},
    {"id": "early", "kind": "wait@1", "with": {"duration_seconds": 1}},
    {"id": "after_late", "kind": "transform@1", "with": {"value": 1}},
    {"id": "after_early", "kind": "transform@1", "with": {"value": 1}}
  ],
  "edges": [
    {"from": "start", "to": "late"},
    {"from": "start", "to": "early"},
    {"from": "late", "to": "after_late"},
    {"from": "early", "to": "after_early"}
  ],
  "output": {"done": true}
}"#;

/// Two timers that fire in one task of Temporal's are taken in the order in which Temporal's library hands them, which is not the order in which they were asked for (Temporal runner §3).
///
/// Scenario: a run of two waits, of 2 seconds and of 1 second, asked for in that order, is carried until its first step's write is made; its worker stops for 3 seconds, so that both timers fire while no worker takes the task; a second worker then carries it to its end.
///
/// Expected behavior:
/// - the run's record holds the token of the shorter wait before that of the longer one.
///
/// It breaks where what is open is polled in the order in which it was asked for.
#[test]
fn two_timers_that_end_in_one_task_are_taken_in_the_order_handed() {
    carried(LIMIT, |rig| async move {
        rig.deployments
            .deploy(&shop(), &[kept("short-waits", SHORT_WAITS, &[])]);
        let graphs = graphs();
        let run = rig
            .serving(
                &graphs,
                Box::pin(async {
                    let run = rig.start_of(SHORT_WAITS, &json!({}), &graphs).await;
                    rig.store.made(2).await;
                    run
                }),
            )
            .await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        rig.serving(&graphs, Box::pin(rig.ended(&run))).await;
        let record = rig.record(&run).await;
        let place = |node: &str| {
            let mut tokens = record.tokens.iter();
            tokens.position(|token| token.node.0 == node).unwrap()
        };
        assert!(place("early") < place("late"), "{:?}", record.tokens);
    });
}

/// A revision's graph that is not given for a cause other than a call not served is said once, at the reading's first try, and the run goes on once the graph is given.
///
/// Scenario: the case `thin_small` is started, and the next two readings of revisions answer that what is kept cannot be read back; a worker whose map holds no graph then carries the run, with time skipped.
///
/// Expected behavior:
/// - one line says that the run's graph is not given, at `error`;
/// - the run ends, and its record gives what the runners' suite expects of the case.
///
/// It breaks where the line is said at each try of the reading.
#[test]
fn a_graph_that_is_not_given_is_said_once() {
    listen();
    carried(LIMIT, |rig| async move {
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let run = rig.start(&case, &graphs()).await;
        rig.deployments.fail(2);
        rig.serving(
            &graphs(),
            Box::pin(async {
                rig.skip_time(&run).await;
                rig.ended(&run).await;
            }),
        )
        .await;
        let said = said_with(&run.0);
        let not_given = said
            .iter()
            .filter(|(_, line)| line.contains("is not given"));
        let levels: Vec<Level> = not_given.map(|(level, _)| *level).collect();
        assert_eq!(levels, [Level::Error], "{said:?}");
        assert_eq!(rig.observed(&run).await, expected(&case));
    });
}

/// Temporal's request that a run's program be cancelled stays in the program's history, and the program goes on to its run's end.
///
/// Scenario: the case `two_waits` is started and carried until its first step's write is made, while its two timers wait; its program is then asked to cancel through Temporal's client, and is carried on with time skipped.
///
/// Expected behavior:
/// - the program ends by its end;
/// - the run's record gives what the runners' suite expects of the case.
///
/// It breaks where the program's timers and activities take the library's own cancellation, which the request reaches: each timer then ends cancelled, the program's task fails at each try, and the test does not end within its time.
#[test]
fn a_request_that_the_program_be_cancelled_changes_nothing_of_the_run() {
    carried(LIMIT, |rig| async move {
        let case = case("two_waits").unwrap();
        rig.deploy(&case);
        let graphs = graphs();
        let body = async {
            let run = rig.start(&case, &graphs).await;
            rig.store.made(2).await;
            rig.cancel(&run).await;
            rig.skip_time(&run).await;
            rig.ended(&run).await;
            run
        };
        let run = rig.serving(&graphs, Box::pin(body)).await;
        assert_eq!(rig.observed(&run).await, expected(&case));
    });
}
