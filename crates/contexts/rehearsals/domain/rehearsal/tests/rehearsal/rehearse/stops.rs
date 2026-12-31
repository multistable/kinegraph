// SPDX-License-Identifier: Apache-2.0
//! How a rehearsal stops (scenario §1, §4, §6): a run that ends on the held clock, with the space and the event that it starts with, a start that is refused, the difference of `status`, what this build does not carry out, and how the record that it stops with is numbered.

use graphs::Name;
use kinegraph_rehearsal::{Beside, NotRehearsed, Uncarried, fit, read, rehearse};
use kinegraph_rehearsals::{Difference, Rehearsed};
use kinegraph_runs::{StartStep, Status};
use machine::NotCarriedOut;
use serde_json::json;

use super::aids::{START, fitted, record_of, rehearsed, tokens};
use crate::pointer;

/// A run that ends is rehearsed to its end, as the run that scenario §1 states: the id `rehearsal`, the revision that its document and its manifests make, `rehearsal` as who started it, the instant at which the scenario starts it, and the clock moved to each instant at which something is due, so a wait of 30 days passes in one move (scenario §1, §4, §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so its switch makes `small` active and the run waits 30 days, once with no `at` and once with the `at` `2026-12-21T09:30:00+00:00`.
///
/// Expected behavior:
/// - the rehearsal stops as `ended`, with no difference, and the record's run is `rehearsal`, of the revision's digest, started by `rehearsal` at the scenario's `at`, written `2026-12-21T09:30:00Z`, or at `2000-01-01T00:00:00Z` where it names none;
/// - the run completed 30 days after it started, with its output, and its tokens are the start's, the transform's, the switch's on `small` and the wait's, in that order.
#[test]
fn a_run_that_ends_is_rehearsed_to_its_end_on_the_held_clock() {
    for (name, at, started, ended) in [
        ("small", None, START, "2000-01-31T00:00:00Z"),
        (
            "small, at an instant",
            Some("2026-12-21T09:30:00+00:00"),
            "2026-12-21T09:30:00Z",
            "2027-01-20T09:30:00Z",
        ),
    ] {
        let fitted = fitted(name);
        assert_eq!(
            fitted.scenario.at,
            at.map(|at| at.parse().unwrap()),
            "{name}"
        );
        let rehearsed = rehearse(&fitted).unwrap();
        let Rehearsed::Ended {
            scenario: _,
            record: _,
            differences,
        } = &rehearsed
        else {
            panic!("{rehearsed:?}");
        };
        assert_eq!(differences.as_slice(), []);
        let record = record_of(&rehearsed);
        assert_eq!(
            [
                &record["run"]["run"],
                &record["run"]["revision"],
                &record["run"]["started_by"],
                &record["run"]["started_at"]
            ],
            [
                &json!("rehearsal"),
                &json!(fitted.revision.digest().as_str()),
                &json!("rehearsal"),
                &json!(started)
            ]
        );
        assert_eq!(
            [
                &record["run"]["status"],
                &record["run"]["output"],
                &record["run"]["ended_at"]
            ],
            [&json!("completed"), &json!({"done": true}), &json!(ended)]
        );
        let pairs = |pairs: &[(&str, &str)]| {
            (pairs.iter())
                .map(|(node, port)| ((*node).to_owned(), (*port).to_owned()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            tokens(&record),
            pairs(&[
                ("start", "main"),
                ("shape", "main"),
                ("route", "small"),
                ("pause", "main")
            ])
        );
    }
}

/// A rehearsed record is numbered as a runner that keeps its runs numbers it: the start writes the record numbered 1, and the run's first step the one numbered 2 (record §1, scenario §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so the run waits 30 days and then completes.
///
/// Expected behavior:
/// - the record is numbered 3, after the start's write and two steps;
/// - the run's own fields, `pause` and `pause`'s token, which the timer's step changed or added, are changed at 3; `start`, `shape`, `route` and `refund`, which the switch skipped, and the tokens of the first three, at 2, by the run's first step.
#[test]
fn a_rehearsed_record_is_numbered_from_the_start_s_write() {
    let rehearsed = rehearse(&fitted("small")).unwrap();
    let Rehearsed::Ended {
        scenario: _,
        record,
        differences: _,
    } = &rehearsed
    else {
        panic!("{rehearsed:?}");
    };
    let mut changed = vec![("run".to_owned(), record.run.changed.get())];
    changed.extend(
        (record.firings.iter()).map(|firing| (firing.node.0.clone(), firing.changed.get())),
    );
    changed.extend((record.tokens.iter()).map(|token| {
        (
            format!("{} {}", token.node.0, token.port.0),
            token.changed.get(),
        )
    }));
    let at = |pairs: &[(&str, u64)]| {
        (pairs.iter())
            .map(|(part, number)| ((*part).to_owned(), *number))
            .collect::<Vec<_>>()
    };

    assert_eq!(record.number.get(), 3);
    assert_eq!(
        changed,
        at(&[
            ("run", 3),
            ("pause", 3),
            ("refund", 2),
            ("route", 2),
            ("shape", 2),
            ("start", 2),
            ("start main", 2),
            ("shape main", 2),
            ("route small", 2),
            ("pause main", 3),
        ]),
    );
}

/// The run's space and its event are the scenario's, or, where it leaves each out, `rehearsal` and the empty object (scenario §1).
///
/// Scenario: a start and a transform `here` whose `value` is the run's space are rehearsed, with no event: once with the space `shop`, and once with no space.
///
/// Expected behavior:
/// - `here` emits `shop` where the scenario names it, and `rehearsal` where it leaves it out;
/// - the record's run has the empty object as its input, each time.
#[test]
fn the_space_and_the_event_are_the_scenario_s_or_the_rehearsal_s() {
    for (name, space) in [
        ("a space named", "shop"),
        ("no space and no event", "rehearsal"),
    ] {
        let record = record_of(&rehearsed(name).unwrap());
        let here = (record["tokens"].as_array().unwrap().iter())
            .find(|token| token["node"] == "here")
            .map(|token| token["payload"].clone());
        assert_eq!(here, Some(json!({"value": space})), "{name}");
        assert_eq!(record["run"]["input"], json!({}), "{name}");
    }
}

/// A start that is refused makes no run, and the rehearsal says so with the start's refusal, and compares nothing (scenario §1, §6).
///
/// Scenario: `thin`, whose `input_schema` requires `cents`, is rehearsed with an empty event, and an expectation of `completed`.
///
/// Expected behavior:
/// - the rehearsal stops as `refused` at `input`, with no difference.
#[test]
fn a_start_that_is_refused_is_rehearsed_as_refused() {
    let rehearsed = rehearsed("no event, expecting completed").unwrap();
    let Rehearsed::Refused {
        scenario: _,
        refusal,
        differences,
    } = rehearsed
    else {
        panic!("{rehearsed:?}");
    };
    assert_eq!((refusal.step, differences.len()), (StartStep::Input, 0));
}

/// The expectation of `status` is read against the run where it ended: a difference where its status is another, at `/expect/status`, and none where it is the same (scenario §5, §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so the run completes, expecting `failed`, and then expecting `completed`.
///
/// Expected behavior:
/// - the first finds one difference, at `/expect/status`, expecting `failed` and finding `completed`; the second finds none.
#[test]
fn a_status_that_is_not_the_one_expected_is_a_difference() {
    for (expected, differences) in [
        (
            "failed",
            vec![Difference::Status {
                at: pointer("/expect/status"),
                expected: Status::Failed,
                found: Status::Completed,
            }],
        ),
        ("completed", Vec::new()),
    ] {
        let rehearsed = rehearsed(&format!("small, expecting {expected}")).unwrap();
        let Rehearsed::Ended {
            scenario: _,
            record: _,
            differences: found,
        } = rehearsed
        else {
            panic!("{rehearsed:?}");
        };
        assert_eq!(found, differences);
    }
}

/// What this build does not carry out is answered once the start is judged, once and whole, and nothing after the start is applied: what the machine refuses of the graph at the start, then the work of each mounted process that the machine takes, then each arrival, which the machine takes none of yet. An expectation of a token is no such thing. A start that is refused is answered as `refused`, whatever else the scenario holds, since no run is made and nothing is compared.
///
/// Scenario: a start and two waits after it are rehearsed, the edge to the second holding a guard, beside `pack`, of the mounted process `shop.pack@1`, and then the receive `asked`, with two arrivals, a request to stop and another after 5 seconds, and an expectation of a token of `a`; then `thin` with no event, so its start is refused, with an arrival and an expectation of a token of `shape`.
///
/// Expected behavior:
/// - the first is not carried out, for the edge's guard and the receive of `asked`, then the mounted work of `pack`, then the arrival at `/arrivals/0` and the one at `/arrivals/1`, and for nothing more;
/// - the second stops as `refused` at `input`, with no difference.
#[test]
fn what_this_build_does_not_carry_out_is_answered_whole() {
    let rehearsal = rehearsed("a guard, a mounted process, a receive, two arrivals and a token");
    let Err(NotRehearsed::NotCarriedOut(things)) = rehearsal else {
        panic!("{rehearsal:?}");
    };
    let asked = Uncarried::Graph(NotCarriedOut::Receive {
        node: Name("asked".to_owned()),
    });
    let pack = Uncarried::Mounted {
        node: Name("pack".to_owned()),
    };
    let arrival = |at: &str| Uncarried::Arrival { at: pointer(at) };
    assert!(matches!(
        things.first(),
        Some(Uncarried::Graph(NotCarriedOut::EdgeGuard {
            from: _,
            port: _,
            to: _,
        }))
    ));
    assert_eq!(
        things.get(1..),
        Some(&[asked, pack, arrival("/arrivals/0"), arrival("/arrivals/1")][..])
    );
    let refused = rehearsed("no event, an arrival and a token");
    let Ok(Rehearsed::Refused {
        scenario: _,
        refusal,
        differences,
    }) = refused
    else {
        panic!("{refused:?}");
    };
    assert_eq!((refusal.step, differences.len()), (StartStep::Input, 0));
}

/// A scenario whose document holds a node of a mounted process fits its document and is not rehearsed, since this build's rehearsal does not carry out the node's work: it is answered with the node named, whether the scenario has a stand-in for the node or none, and whatever that stand-in is; and once, where the machine refuses the node for a port that does not close.
///
/// Scenario: a document of a start and `pack`, a node of the mounted process `shop.pack@1`, is rehearsed with no stand-in; with one of `emits`, on a port of the kind's; with one whose emission names a port that the kind does not state; and with an effect's answer. Then, with no stand-in, beside a kind whose port `packed` does not close.
///
/// Expected behavior:
/// - each of the first four is not carried out, for the mounted work of `pack`, and for nothing more;
/// - the last is not carried out for the port `packed` of `pack`, as the machine refuses it, and for nothing more.
#[test]
fn a_scenario_of_mounted_work_is_not_rehearsed_with_a_stand_in_or_without_one() {
    let document = json!({
        "kinegraph": 1,
        "name": "packing",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pack", "kind": "shop.pack@1"}
        ],
        "edges": [{"from": "start", "to": "pack"}]
    })
    .to_string();
    let lock_file = |closes: bool| {
        json!({"lock": 1, "kinds": [{
            "manifest": 1,
            "kind": "shop.pack",
            "version": "1",
            "shape": "process",
            "description": "Pack an order.",
            "config": {"type": "object", "additionalProperties": false},
            "ports": {
                "lost": {"closes": true, "schema": {"type": "object"}},
                "packed": {"closes": closes, "schema": {"type": "object"}}
            },
            "runner": "temporal",
            "timeout_seconds": 60
        }]})
        .to_string()
    };
    let work = || Uncarried::Mounted {
        node: Name("pack".to_owned()),
    };
    let open = Uncarried::Graph(NotCarriedOut::Mounted {
        node: Name("pack".to_owned()),
        port: Name("packed".to_owned()),
    });
    let emits = json!({"pack": {"emits": [{"port": "packed", "payload": {}}]}});
    for (stand_ins, closes, uncarried) in [
        (json!({}), true, work()),
        (emits, true, work()),
        (json!({"pack": {"emits": [{"port": "none"}]}}), true, work()),
        (json!({"pack": {"output": {}}}), true, work()),
        (json!({}), false, open),
    ] {
        let scenario = json!({
            "scenario": 1,
            "name": "an order",
            "document": "packing.json",
            "stand_ins": stand_ins
        });
        let beside = Beside {
            document: Some(&document),
            lock_file: Some(&lock_file(closes)),
        };
        let fitted = fit(read(&scenario.to_string()).unwrap(), beside).unwrap();
        let Err(NotRehearsed::NotCarriedOut(things)) = rehearse(&fitted) else {
            panic!("rehearsed with {stand_ins}");
        };
        assert_eq!(things, [uncarried], "{stand_ins}");
    }
}

/// A scenario whose document holds a receive fits its document and is not rehearsed, since this build does not carry out a receive: it is answered with the node named, and with each message that the scenario sends.
///
/// Scenario: a document of a start, a transform after it, `asked`, a receive named `nudge`, and a transform after it, is rehearsed with no arrival; and with a message to `nudge` after 5 seconds.
///
/// Expected behavior:
/// - the first is not carried out, for the receive of `asked`, and for nothing more;
/// - the second for that receive and then for the arrival at `/arrivals/0`.
#[test]
fn a_scenario_of_a_receive_is_not_rehearsed_with_a_message_or_without_one() {
    let document = json!({
        "kinegraph": 1,
        "name": "nudged",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "sent", "kind": "transform@1", "with": {"value": 1}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "told", "kind": "transform@1", "with": {"value": {"$expr": "steps.asked.output"}}}
        ],
        "edges": [{"from": "start", "to": "sent"}, {"from": "asked", "to": "told"}]
    })
    .to_string();
    let receive = Uncarried::Graph(NotCarriedOut::Receive {
        node: Name("asked".to_owned()),
    });
    let arrival = Uncarried::Arrival {
        at: pointer("/arrivals/0"),
    };
    let message =
        json!([{"after_seconds": 5, "message": {"receive": "nudge", "payload": {"by": "Ann"}}}]);
    for (arrivals, not_carried_out) in [
        (json!([]), vec![receive.clone()]),
        (message, vec![receive, arrival]),
    ] {
        let scenario = json!({
            "scenario": 1,
            "name": "a nudge",
            "document": "nudged.json",
            "arrivals": arrivals
        });
        let beside = Beside {
            document: Some(&document),
            lock_file: None,
        };
        let fitted = fit(read(&scenario.to_string()).unwrap(), beside).unwrap();
        let Err(NotRehearsed::NotCarriedOut(things)) = rehearse(&fitted) else {
            panic!("rehearsed with {arrivals}");
        };
        assert_eq!(things, not_carried_out, "{arrivals}");
    }
}
