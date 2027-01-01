// SPDX-License-Identifier: Apache-2.0
//! What a run takes of the signals that the program of its mounted process sends (Temporal runner §6): each emission and each end, in the order in which they were sent and before the timers of their task (Temporal runner §3), by a program carried on from its history too, and what a signal that cannot be read changes.

use std::time::Duration;

use graphs::Name;
use kinegraph_runs::RunId;
use kinegraph_runs::record::Status;
use log::Level;
use machine::{job_key, root_tag};
use serde_json::{Value, json};
use temporalio_common::protos::temporal::api::enums::v1::EventType;

use super::author::{Act, EMISSION, ENDED, authored, emits, let_go};
use super::started::{program_of, said_to};
use super::{BEHIND, LIMIT, cancelled, closings, deployed, failures, places, ran, seen};
use crate::history::Behind;
use crate::said::{listen, said_with};
use crate::temporal::{carried, graphs};

/// Returns the act of saying that the work ended with the failure `error_type`, whose details are `details`.
fn fails(error_type: &str, details: &Value) -> Act {
    let failure =
        json!({"type": error_type, "message": "It tore.", "details": details, "retryable": false});
    Act::Says(ENDED, json!({"failure": failure}))
}

/// Returns the port of each closing and, of a closing on `failed`, the type and the details of its error, or its payload.
fn told(closings: Vec<(&str, &str, &Value)>) -> Vec<(String, Value)> {
    let mut told: Vec<(String, Value)> = (closings.into_iter())
        .map(|(node, port, payload)| {
            let of = if port == "failed" {
                payload["type"].clone()
            } else {
                payload.clone()
            };
            (format!("{node} {port}"), of)
        })
        .collect();
    told.sort_by(|one, other| one.0.cmp(&other.0));
    told
}

/// A mounted process closes once, by the first thing that its program says, and what its program says after changes nothing.
///
/// Scenario: a run of three mounted processes is carried to its end. The program of `pair` emits parcel 1, then parcel 2, and then says that it ended; that of `late` says that it ended, with nothing, and then emits; that of `kept` waits until the five signals of the other two were taken, and then emits, so that the run is open as they come.
///
/// Expected behavior:
/// - `pair` closes on `packed` with parcel 1, and what follows it on `packed` fires, and nothing on `failed`;
/// - `late` closes on `failed` with `closing.missing`, and what follows it on `failed` fires, and nothing on `packed`;
/// - `kept` closes on `packed`, and the run completes;
/// - the timer of each of the three deadlines is cancelled, and `late`, whose program ended by itself, is not asked to be cancelled, as `pair` and `kept` are.
#[test]
fn a_mounted_process_closes_by_the_first_thing_that_its_program_says() {
    carried(LIMIT, |rig| async move {
        let nodes = [
            ("pair", "shop", 20),
            ("late", "shop", 20),
            ("kept", "shop", 20),
        ];
        let acts = |node: &str| match node {
            "pair" => vec![emits("e1", 1), emits("e2", 2), Act::Says(ENDED, json!({}))],
            "late" => vec![Act::Says(ENDED, json!({})), emits("e3", 3)],
            _ => vec![Act::Held, emits("e4", 4)],
        };
        let rigged = &rig;
        let meanwhile = |run: RunId| async move {
            let _ = seen(rigged, &run, EventType::WorkflowExecutionSignaled, 5).await;
            let_go(rigged, &program_of(&run, "kept")).await;
        };
        let run = ran(&rig, &nodes, acts, meanwhile).await;
        let record = rig.record(&run).await;
        let expected = [
            ("kept packed", json!({"parcel": 4})),
            ("late failed", json!("closing.missing")),
            ("pair packed", json!({"parcel": 1})),
        ]
        .map(|(closing, of)| (closing.to_owned(), of));
        assert_eq!(told(closings(&record, &nodes)), expected);
        let mut after: Vec<&str> = (record.tokens.iter())
            .map(|token| token.node.0.as_str())
            .filter(|node| node.contains('_'))
            .collect();
        after.sort_unstable();
        assert_eq!(after, ["kept_packed", "late_failed", "pair_packed"]);
        let status = &record.run.status;
        assert!(matches!(status, Status::Completed { .. }), "{status:?}");
        let history = rig.history(&run).await;
        assert_eq!(places(&history, EventType::TimerCanceled).len(), 3);
        let programs = ["pair", "kept"].map(|node| program_of(&run, node));
        assert_eq!(cancelled(&history), programs);
    });
}

/// The failure with which the program of a mounted process ended is judged against what its kind states, as each failure that a worker gives is (errors §4).
///
/// Scenario: the kind `shop.pack@1` states one failure, `shop.torn`, whose details hold `side`, a whole number. A run of three such processes is carried to its end: the program of `stated` ends with `shop.torn` and the side 1; that of `unfit` with `shop.torn` and a side that is a text; that of `unstated` with `shop.lost`, which the kind does not state.
///
/// Expected behavior:
/// - each closes on `failed`;
/// - `stated` with the error that its program gave, whole: its type, its message and its details;
/// - `unfit` and `unstated` with `failure.violated`.
#[test]
fn a_mounted_process_s_failure_is_judged_against_what_its_kind_states() {
    carried(LIMIT, |rig| async move {
        let nodes = [
            ("stated", "shop", 20),
            ("unfit", "shop", 20),
            ("unstated", "shop", 20),
        ];
        let acts = |node: &str| match node {
            "stated" => vec![fails("shop.torn", &json!({"side": 1}))],
            "unfit" => vec![fails("shop.torn", &json!({"side": "left"}))],
            _ => vec![fails("shop.lost", &json!({}))],
        };
        let run = ran(&rig, &nodes, acts, |_| async {}).await;
        let record = rig.record(&run).await;
        let closed = closings(&record, &nodes);
        let given = json!({"type": "shop.torn", "message": "It tore.", "details": {"side": 1}});
        let stated = closed
            .iter()
            .find(|(node, _, _)| *node == "stated")
            .unwrap();
        assert_eq!(*stated.2, given);
        let expected = [
            ("stated failed", "shop.torn"),
            ("unfit failed", "failure.violated"),
            ("unstated failed", "failure.violated"),
        ]
        .map(|(closing, error)| (closing.to_owned(), json!(error)));
        assert_eq!(told(closed), expected);
    });
}

/// The signals of one task of Temporal's are taken in the order in which they came, and before the end of each timer of that task (Temporal runner §3); and a run's program carried on from its history by another worker takes them so again, and hears the mounted process that is at work.
///
/// Scenario: a run of three mounted processes is carried until Temporal has said that the program of each started, and the server's worker stops; the work of `first` and of `second` may take 3 seconds, and passes its deadline while no worker serves. The run's program is then signalled that `first` emitted parcel 1, that it emitted parcel 2 and that it ended with nothing, and that `second` ended with nothing and that it emitted. A second worker takes them, in one task, and stops; a third carries the program on from its history, and the program of `kept`, which waited, emits.
///
/// Expected behavior:
/// - the run's program's history holds the end of both timers, and then the five signals, with no task begun between them, so they came in one task; where they did not, the test fails, and says so, since it then holds nothing;
/// - `first` closed on `packed` with parcel 1, and `second` on `failed` with `closing.missing`, neither with `attempt.timed_out`;
/// - `kept` closed on `packed`, and no task of the program failed;
/// - the programs of `first` and of `kept` alone were asked to be cancelled: a deadline whose timer ended in the task of what settled its attempt before it changes nothing.
///
/// It breaks where what ends of what is open is taken before a signal, where a signal of a task is taken before one that came first, and where one alone is taken as the program is woken.
#[test]
fn the_signals_of_a_task_are_taken_in_their_order_and_before_its_timers() {
    carried(LIMIT, |rig| async move {
        let nodes = [
            ("first", "shop", 3),
            ("second", "shop", 3),
            ("kept", "shop", 40),
        ];
        let document = deployed(&rig, &nodes);
        let graphs = graphs();
        let acts = |_: &str| vec![Act::Held, emits("e5", 5)];
        let body = authored(&rig, acts, async {
            let first = async {
                let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
                let _ = seen(&rig, &run, EventType::ChildWorkflowExecutionStarted, 3).await;
                run
            };
            let run = rig.serving(&graphs, Box::pin(first)).await;
            tokio::time::sleep(Duration::from_secs(4)).await;
            let job = |node: &str| job_key(&run, &Name(node.to_owned()), &root_tag()).0;
            let emission = |node: &str, id: &str, parcel: u32| json!({"job": job(node), "id": id, "port": "packed", "payload": {"parcel": parcel}});
            let signals = [
                (EMISSION, emission("first", "e1", 1)),
                (EMISSION, emission("first", "e2", 2)),
                (ENDED, json!({"job": job("first")})),
                (ENDED, json!({"job": job("second")})),
                (EMISSION, emission("second", "e3", 3)),
            ];
            for (signal, given) in &signals {
                said_to(&rig, &run, signal, given).await;
            }
            let taken = seen(&rig, &run, EventType::WorkflowExecutionSignaled, 5);
            let _ = rig.serving(&graphs, Box::pin(taken)).await;
            let third = async {
                let_go(&rig, &program_of(&run, "kept")).await;
                rig.ended(&run).await;
            };
            rig.serving(&graphs, Box::pin(third)).await;
            run
        });
        let run = body.await;

        let history = rig.history(&run).await;
        let fired = places(&history, EventType::TimerFired);
        let signaled = places(&history, EventType::WorkflowExecutionSignaled);
        assert_eq!((fired.len(), signaled.len()), (2, 6));
        let one_task = &history[fired[0]..signaled[4]];
        assert!(
            fired[1] < signaled[0] && places(one_task, EventType::WorkflowTaskStarted).is_empty(),
            "the signals did not come in the task of the two timers' ends, after them, and the test holds nothing of their order: {fired:?} {signaled:?}"
        );
        assert_eq!(failures(&history), []);
        let expected = [
            ("first packed", json!({"parcel": 1})),
            ("kept packed", json!({"parcel": 5})),
            ("second failed", json!("closing.missing")),
        ]
        .map(|(closing, of)| (closing.to_owned(), of));
        assert_eq!(told(closings(&rig.record(&run).await, &nodes)), expected);
        let programs = ["first", "kept"].map(|node| program_of(&run, node));
        assert_eq!(cancelled(&history), programs);
    });
}

/// A signal that cannot be read, or that names a job that the run asked for no mounted process of, changes nothing: the server says so once, at `error`, with nothing of what the signal holds, and the run goes on.
///
/// Scenario: the program of `pack` sends nine signals: emissions that are a text, that hold no payload, a member more, a number as their id, and the job of another run; and ends whose failure is none that a `settle` could hold, whose failure is null, that hold a member more, and that name the job of another run. Each holds the word `unspoken`, but the one with a null. The server's worker stops, another carries the run's program on from its history, and the program of `pack` then emits on `packed`.
///
/// Expected behavior:
/// - the server said one line of each of the nine, at `error`, with the space, the run and the signal's name: that it cannot be read, or, of the two of another run's job, that it names no job of a mounted process of the run's; and none holds `unspoken`;
/// - no line is said again by the worker that carried the program on;
/// - `pack` closed on `packed`, by the one emission that could be read.
#[test]
fn a_signal_that_cannot_be_read_changes_nothing_and_is_said_once() {
    listen();
    carried(LIMIT, |rig| async move {
        let nodes = [("pack", "shop", 40)];
        let document = deployed(&rig, &nodes);
        let graphs = graphs();
        let acts = |_: &str| {
            let mut acts: Vec<Act> = [
                (EMISSION, json!("unspoken")),
                (EMISSION, json!({"id": "unspoken", "port": "packed"})),
                (EMISSION, json!({"id": "e1", "port": "packed", "payload": {"parcel": 1}, "by": "unspoken"})),
                (EMISSION, json!({"id": 1, "port": "packed", "payload": "unspoken"})),
                (EMISSION, json!({"job": "unspoken", "id": "e1", "port": "packed", "payload": {"parcel": 1}})),
                (ENDED, json!({"failure": {"unspoken": 1}})),
                (ENDED, json!({"failure": null})),
                (ENDED, json!({"result": "unspoken"})),
                (ENDED, json!({"job": "unspoken"})),
            ]
            .into_iter()
            .map(|(signal, given)| Act::Says(signal, given))
            .collect();
            acts.extend([Act::Held, emits("e2", 2)]);
            acts
        };
        let body = authored(&rig, acts, async {
            let first = async {
                let run = (rig.start_by(&document, &json!({}), &graphs, &Behind(BEHIND))).await;
                let _ = seen(&rig, &run, EventType::WorkflowExecutionSignaled, 9).await;
                run
            };
            let run = rig.serving(&graphs, Box::pin(first)).await;
            let second = async {
                let_go(&rig, &program_of(&run, "pack")).await;
                rig.ended(&run).await;
            };
            rig.serving(&graphs, Box::pin(second)).await;
            run
        });
        let run = body.await;

        let of = |signal: &str, why: &str| {
            let line = format!(
                "the run {} of the space shop takes nothing of a signal `{signal}`: {why}",
                run.0
            );
            (Level::Error, line)
        };
        let unread = "it cannot be read";
        let unknown = "it names no job of a mounted process of the run's";
        let expected = [
            of(EMISSION, unread),
            of(EMISSION, unread),
            of(EMISSION, unread),
            of(EMISSION, unread),
            of(EMISSION, unknown),
            of(ENDED, unread),
            of(ENDED, unread),
            of(ENDED, unread),
            of(ENDED, unknown),
        ];
        let said: Vec<(Level, String)> = (said_with(&run.0).into_iter())
            .filter(|(_, line)| line.contains("a signal"))
            .collect();
        assert_eq!(said, expected);
        let expected = [("pack packed".to_owned(), json!({"parcel": 2}))];
        assert_eq!(told(closings(&rig.record(&run).await, &nodes)), expected);
    });
}
