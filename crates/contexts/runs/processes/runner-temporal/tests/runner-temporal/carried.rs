// SPDX-License-Identifier: Apache-2.0
//! The program on Temporal's development server: a run carried to its end through the runner, the server's worker and its two activities, over the ports' adapters in memory, gives what the runners' suite expects of its case.

use std::time::Duration;

use kinegraph_runs::record::Status;

use kinegraph_runner::Runner;

use crate::shop;
use crate::stored::Stored;
use crate::temporal::{carried, carried_over, case, expected, graphs};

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
        let case = case("thin_small");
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
        let case = case("two_waits");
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
        let case = case("thin_small");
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
/// - the write numbered 2 reached the store twice: lost, and made;
/// - each run's record gives what the runners' suite expects of the case, and the two are numbered alike.
///
/// It breaks where the record's write answers as made a write that it did not make: the next write carries only what changed after it, and the record lacks the first step's firings.
#[test]
fn a_write_that_the_store_does_not_serve_is_made_again() {
    carried_over(Stored::losing(1), LIMIT, |rig| async move {
        let case = case("thin_small");
        rig.deploy(&case);
        let graphs = graphs();
        rig.serving(
            &graphs,
            Box::pin(async {
                let lost = rig.start(&case, &graphs).await;
                rig.skip_time(&lost).await;
                rig.ended(&lost).await;
                let lost_tries = rig.store.tried();
                assert_eq!(lost_tries.iter().filter(|&&number| number == 2).count(), 2);
                let served = rig.start(&case, &graphs).await;
                rig.skip_time(&served).await;
                rig.ended(&served).await;
                assert_eq!(rig.observed(&lost).await, expected(&case));
                assert_eq!(rig.observed(&served).await, expected(&case));
                assert_eq!(
                    rig.record(&lost).await.number,
                    rig.record(&served).await.number
                );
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
        let case = case("thin_small");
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
