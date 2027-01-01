// SPDX-License-Identifier: Apache-2.0
//! The program on Temporal's development server: a run carried to its end through the runner, the server's worker and its two activities, over the ports' adapters in memory, gives what the runners' suite expects of its case; what it does with the messages that it is handed (`messages.rs`), and with the programs of its mounted processes (`mounted.rs`).

mod messages;
pub(crate) mod mounted;

use std::time::Duration;

use kinegraph_runs::record::Status;

use kinegraph_runner::{Ran, Runner, case, observed};
use log::Level;
use serde_json::json;
use temporalio_common::protos::temporal::api::enums::v1::EventType;
use tokio::sync::mpsc::unbounded_channel;

use crate::driver::{by_step, issued};
use crate::kept_texts::kept;
use crate::said::{listen, said_with};
use crate::shop;
use crate::stored::{Losing, Stored};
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
/// Scenario: the case `thin_small` is started over a map of checked graphs of its own, and carried by a worker whose map is empty until its first step's write is made, which sets its timer; its worker stops; a second worker, over an empty map of checked graphs, serves the server's queue, and time is skipped.
///
/// Expected behavior:
/// - the first worker's map holds the revision's graph once its reading of the start has answered, which loaded it, and its program, which found it there, failed no task;
/// - the second worker's map holds no graph as it starts;
/// - the program ends, and the record gives what the runners' suite expects of the case;
/// - the steps that the program told its watcher, across both workers, are numbered from 1 with no gap, and give the case's commands, the step that the second worker made again taken once.
///
/// It breaks where a program that does not find its graph in the map does not ask for it to be loaded: the task fails each time it is handed again, and the test does not end within its limit. And it breaks where the reading answers before it loads the graph: the first worker's program then fails its task; and where the driver keeps every tell of a step: the step that the second worker made again is counted twice.
#[test]
fn a_run_is_carried_on_by_a_worker_whose_map_holds_no_graph() {
    carried(LIMIT, |mut rig| async move {
        let (watcher, steps) = unbounded_channel();
        rig.watcher = Some(watcher);
        let case = case("thin_small").unwrap();
        rig.deploy(&case);
        let first = graphs();
        let run = rig
            .serving(
                &first,
                Box::pin(async {
                    let run = rig.start(&case, &graphs()).await;
                    rig.store.made(2).await;
                    run
                }),
            )
            .await;
        let revision = rig.revision(&run).await;
        assert!(first.held_graph(&shop(), &revision).is_some());
        let history = rig.history(&run).await;
        let failed = history
            .iter()
            .filter(|event| event.event_type() == EventType::WorkflowTaskFailed);
        assert_eq!(
            failed.count(),
            0,
            "the first worker's program did not find the graph"
        );
        let second = graphs();
        assert_eq!(second.held_graph(&shop(), &revision), None);
        rig.serving(
            &second,
            Box::pin(async {
                rig.skip_time(&run).await;
                rig.ended(&run).await;
            }),
        )
        .await;
        let told = by_step(steps, &run);
        let numbers: Vec<u64> = told.keys().map(|number| number.get()).collect();
        let counted: Vec<u64> = (1..=numbers.len().try_into().unwrap()).collect();
        assert_eq!(numbers, counted);
        let ran = Ran {
            run: run.clone(),
            record: rig.record(&run).await,
            replies: Vec::new(),
            commands: Some(issued(told)),
        };
        assert_eq!(observed(&ran), case.expected);
    });
}

/// Each write of the record whose first try the store does not serve is made again by Temporal, and the run's record at its end holds what the state held (record law R2), for a runner whose writes can be lost.
///
/// Scenario: the store loses the first try of each write of the record that reaches it, as the adapter in memory of `ports/kept-runs` answers with `Fault::Unavailable`; the case `two_waits` is carried with time skipped.
///
/// Expected behavior:
/// - the run's record gives what the runners' suite expects of the case;
/// - each write from the second, the first after the start's, to the record's number reached the store twice: its first try lost, and then a try that was made.
///
/// It breaks where the record's write answers as made a write that it did not make: no write is tried again, each next one carries only what changed after the last, and the run's record holds nothing of the steps, as the start wrote it.
#[test]
fn each_write_whose_first_try_is_lost_is_made_again() {
    carried_over(
        Stored::losing(Losing::FirstTries),
        LIMIT,
        |rig| async move {
            let case = case("two_waits").unwrap();
            rig.deploy(&case);
            let graphs = graphs();
            let body = async {
                let run = rig.start(&case, &graphs).await;
                rig.skip_time(&run).await;
                rig.ended(&run).await;
                run
            };
            let run = rig.serving(&graphs, Box::pin(body)).await;
            assert_eq!(rig.observed(&run).await, expected(&case));
            let tried = rig.store.tried();
            for number in 2..=rig.record(&run).await.number.get() {
                let of_it = tried.iter().filter(|(of, _)| *of == number);
                let made: Vec<bool> = of_it.map(|(_, made)| *made).collect();
                assert_eq!(
                    made,
                    [false, true],
                    "the write numbered {number}: {tried:?}"
                );
            }
        },
    );
}

/// A write of the record that is kept and whose answer is lost is made once: Temporal tries it again, the store answers that try as made and changes nothing, and the program goes on; the line of the try whose answer was lost says that the write is not known to be made, not that it is not made.
///
/// Scenario: the store keeps the first try of each write of the record that reaches it, and answers it as a write that it did not serve; the case `two_waits` is carried with time skipped.
///
/// Expected behavior:
/// - the run's record gives what the runners' suite expects of the case;
/// - each write from the second, the first after the start's, to the record's number reached the store twice: its first try not answered as made, and then a try that was, whatever came of another write between the two; and each changed the record once;
/// - a line is said of each such write, at `warn`, that it is not known to be made, and none that it is not made.
///
/// It breaks where the line says that the write is not made, and where a write that the store did not serve is answered as one of a run that is not kept: Temporal does not try it again.
#[test]
fn a_write_kept_and_not_answered_is_made_once() {
    listen();
    carried_over(
        Stored::losing(Losing::FirstAnswers),
        LIMIT,
        |rig| async move {
            let case = case("two_waits").unwrap();
            rig.deploy(&case);
            let graphs = graphs();
            let body = async {
                let run = rig.start(&case, &graphs).await;
                rig.skip_time(&run).await;
                rig.ended(&run).await;
                run
            };
            let run = rig.serving(&graphs, Box::pin(body)).await;
            assert_eq!(rig.observed(&run).await, expected(&case));
            let writes: Vec<u64> = (2..=rig.record(&run).await.number.get()).collect();
            let mut tried = rig.store.tried();
            // A step's write waits for none before it, so a later one can come between two tries of one.
            tried.sort_by_key(|(number, _)| *number);
            let twice: Vec<(u64, bool)> = (writes.iter())
                .flat_map(|number| [(*number, false), (*number, true)])
                .collect();
            assert_eq!(tried, twice);
            assert_eq!(rig.store.changed(), writes);
            let said: Vec<(Level, String)> = (said_with(&run.0).into_iter())
                .filter(|(_, line)| line.contains("a write of the record"))
                .collect();
            assert_eq!(said.len(), writes.len(), "{said:?}");
            for (level, line) in &said {
                assert_eq!(*level, Level::Warn, "{line}");
                assert!(line.contains(" is not known to be made: "), "{line}");
            }
        },
    );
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
/// - the program's history holds the two timers' ends with no task begun between them, so they ended in one task; where they did not, the test fails, and says so, since it then holds nothing;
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
        let history = rig.history(&run).await;
        let fired: Vec<usize> = (history.iter().enumerate())
            .filter(|(_, event)| event.event_type() == EventType::TimerFired)
            .map(|(at, _)| at)
            .collect();
        let between = history[fired[0]..fired[1]].iter();
        let begun = between.filter(|event| event.event_type() == EventType::WorkflowTaskStarted);
        assert_eq!(
            begun.count(),
            0,
            "the two timers did not end in one task of Temporal's, and the test holds nothing of their order"
        );
        let record = rig.record(&run).await;
        let place = |node: &str| {
            let mut tokens = record.tokens.iter();
            tokens.position(|token| token.node.0 == node).unwrap()
        };
        assert!(place("early") < place("late"), "{:?}", record.tokens);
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
