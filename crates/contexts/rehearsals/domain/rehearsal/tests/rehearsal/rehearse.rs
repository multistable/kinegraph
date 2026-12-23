// SPDX-License-Identifier: Apache-2.0
//! The rehearsal against scenario §1, §2, §4 and §6: a scenario that fits its document, run on the machine with a held clock and its stand-ins, how it stops, the record that it gives, the difference of `status`, and what this build does not carry out; and law N1.

use kinegraph_rehearsal::{NotRead, NotRehearsed, Uncarried, rehearse};
use kinegraph_rehearsals::{Difference, Rehearsed};
use kinegraph_runs::{StartStep, Status};
use machine::NotCarriedOut;
use serde_json::{Value, json};

use crate::{Beside, Fitted, fit, pointer, read};

/// The instant at which a run starts where a scenario names none (scenario §1).
const START: &str = "2000-01-01T00:00:00Z";

/// Returns the manifest of the effect `shop.refund`, as the reader's tests have it, with its retry, 3 attempts and a first wait of 1.5 seconds that doubles, and with an example whose output holds the `refund_id` `r0` where `example` says so.
#[cfg(test)]
fn refund(example: Example) -> Value {
    let mut manifest = crate::refund();
    if let Some(fields) = manifest.as_object_mut() {
        fields.insert(
            "retry".to_owned(),
            json!({"attempts": 3, "first_seconds": 1.5, "factor": 2}),
        );
        if let Example::Given = example {
            fields.insert(
                "examples".to_owned(),
                json!([{"with": {"order_id": "o1"}, "port": "main", "output": {"refund_id": "r0"}}]),
            );
        }
    }
    manifest
}

/// Returns the text of the document `thin`, the thin workflow: a start; a transform `shape` that reads the input's `cents`; a switch `route` that makes `big` active where they are more than 100, and else its default `small`; the effect `refund` of `shop.refund@1` on `big`; and the wait `pause` of 30 days on `small`. The run's output is `{"done": true}`, and its input holds `cents`.
#[cfg(test)]
fn thin() -> String {
    json!({
        "kinegraph": 1,
        "name": "thin",
        "input_schema": {"type": "object", "required": ["cents"]},
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "shape", "kind": "transform@1", "with": {"value": {"cents": {"$expr": "input.cents"}}}},
            {"id": "route", "kind": "switch@1", "with": {
                "cases": [{"port": "big", "when": {"$expr": "steps.shape.output.value.cents > 100"}}],
                "default_port": "small"
            }},
            {"id": "refund", "kind": "shop.refund@1", "with": {"order_id": "o1"}},
            {"id": "pause", "kind": "wait@1", "with": {"duration_seconds": 2_592_000}}
        ],
        "edges": [
            {"from": "start", "to": "shape"},
            {"from": "shape", "to": "route"},
            {"from": "route", "port": "big", "to": "refund"},
            {"from": "route", "port": "small", "to": "pause"}
        ],
        "output": {"done": true}
    })
    .to_string()
}

/// Returns the text of a document of a start and two waits after it, `a` of `a_seconds` and `b` of `b_seconds`, in that order, the edge from the start to `b` holding a guard where `guarded` says so, and the output `{"done": true}`.
#[cfg(test)]
fn waits(a_seconds: u32, b_seconds: u32, guarded: Guarded) -> String {
    let mut to_b = json!({"from": "start", "to": "b"});
    if let (Guarded::Yes, Some(edge)) = (guarded, to_b.as_object_mut()) {
        edge.insert("when".to_owned(), json!({"$expr": "true"}));
    }
    let edges = vec![json!({"from": "start", "to": "a"}), to_b];
    json!({
        "kinegraph": 1,
        "name": "waits",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "a", "kind": "wait@1", "with": {"duration_seconds": a_seconds}},
            {"id": "b", "kind": "wait@1", "with": {"duration_seconds": b_seconds}}
        ],
        "edges": edges,
        "output": {"done": true}
    })
    .to_string()
}

/// Whether the manifest of `shop.refund` holds an example.
#[derive(Clone, Copy)]
enum Example {
    /// It holds one, whose output holds the `refund_id` `r0`.
    Given,
    /// It holds none.
    None,
}

/// Whether the edge from the start to `b` of [`waits`] holds a guard.
#[derive(Clone, Copy)]
enum Guarded {
    /// It holds the guard `true`.
    Yes,
    /// It holds none.
    No,
}

/// Returns a scenario named `a rehearsal` of the document at `returns.json`, with `more`'s members beside its own.
#[cfg(test)]
fn scenario(more: &Value) -> Value {
    let mut scenario = json!({"scenario": 1, "name": "a rehearsal", "document": "returns.json"});
    if let (Some(fields), Some(more)) = (scenario.as_object_mut(), more.as_object()) {
        fields.extend(more.clone());
    }
    scenario
}

/// Returns `scenario` read and fitted to `document`, beside a lock file that holds `shop.refund`'s manifest, with an example where `example` says so.
#[cfg(test)]
fn fitted_to(document: &str, example: Example, scenario: &Value) -> Fitted {
    let lock_file = json!({"lock": 1, "kinds": [refund(example)]}).to_string();
    let fitted: Result<Fitted, NotRead> = read(&scenario.to_string()).and_then(|read| {
        fit(
            read,
            Beside {
                document: Some(document),
                lock_file: Some(&lock_file),
            },
        )
    });
    fitted.unwrap()
}

/// Returns what rehearsing `more`, a scenario of `thin`, beside the lock file with no example, gives.
#[cfg(test)]
fn rehearsed(more: &Value) -> Rehearsed {
    rehearse(&fitted_to(&thin(), Example::None, &scenario(more))).unwrap()
}

/// Returns the record of a rehearsal that stopped as `ended` or `unanswered`, as a value.
#[cfg(test)]
fn record_of(rehearsed: &Rehearsed) -> Value {
    match rehearsed {
        Rehearsed::Ended {
            scenario: _,
            record,
            differences: _,
        }
        | Rehearsed::Unanswered {
            scenario: _,
            node: _,
            record,
            differences: _,
        } => serde_json::to_value(record).unwrap(),
        Rehearsed::Refused {
            scenario: _,
            refusal: _,
            differences: _,
        } => panic!("a refused start has no record"),
    }
}

/// Returns the attempts at `node`'s work that `record` holds, as values.
#[cfg(test)]
fn attempts(record: &Value, node: &str) -> Vec<Value> {
    let firings = record["firings"].as_array().unwrap();
    let firing = firings
        .iter()
        .find(|firing| firing["node"] == node)
        .unwrap();
    firing["attempts"].as_array().unwrap().clone()
}

/// Returns the node and the port of each token that `record` holds, in its order.
#[cfg(test)]
fn tokens(record: &Value) -> Vec<(String, String)> {
    (record["tokens"].as_array().unwrap().iter())
        .map(|token| {
            (
                token["node"].as_str().unwrap().to_owned(),
                token["port"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// A run that ends is rehearsed to its end, as the run that scenario §1 states: the id `rehearsal`, the revision that its document and its manifests make, `rehearsal` as who started it, the instant at which the scenario starts it, and the clock moved to each instant at which something is due, so a wait of 30 days passes in one move (scenario §1, §4, §6).
///
/// Scenario: `thin` is rehearsed with 5 cents, so its switch makes `small` active and the run waits 30 days, once with no `at` and once with an `at`.
///
/// Expected behavior:
/// - the rehearsal stops as `ended`, with no difference, and the record's run is `rehearsal`, of the revision's digest, started by `rehearsal` at the scenario's `at`, or at `2000-01-01T00:00:00Z` where it names none;
/// - the run completed 30 days after it started, with its output, and its tokens are the start's, the transform's, the switch's on `small` and the wait's, in that order.
#[test]
fn a_run_that_ends_is_rehearsed_to_its_end_on_the_held_clock() {
    for (at, ended) in [
        (None, "2000-01-31T00:00:00Z"),
        (Some("2026-12-21T09:30:00+00:00"), "2027-01-20T09:30:00Z"),
    ] {
        let mut more = json!({"event": {"cents": 5}});
        if let (Some(fields), Some(at)) = (more.as_object_mut(), at) {
            fields.insert("at".to_owned(), json!(at));
        }
        let fitted = fitted_to(&thin(), Example::None, &scenario(&more));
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
        let started = at.map_or(START, |_| "2026-12-21T09:30:00Z");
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

/// A start that is refused makes no run, and the rehearsal says so with the start's refusal, and compares nothing (scenario §1, §6).
///
/// Scenario: `thin`, whose `input_schema` requires `cents`, is rehearsed with an empty event, and an expectation of `completed`.
///
/// Expected behavior:
/// - the rehearsal stops as `refused` at `input`, with no difference.
#[test]
fn a_start_that_is_refused_is_rehearsed_as_refused() {
    let rehearsed = rehearsed(&json!({"expect": {"status": "completed"}}));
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

/// Each attempt is answered from the node's stand-in by its number, an attempt past the list's end by its last, at the instant from which it may start, so a wait before another attempt passes on the held clock; and the record hands out no job: an attempt ends at the instant from which it may start (scenario §2, §4, §6).
///
/// Scenario: `thin` is rehearsed with 500 cents, so `refund` is asked for, whose retry makes 3 attempts with a first wait of 1.5 seconds that doubles: once with the stand-in `shop.busy`, that another attempt could help, then an output; once with `shop.busy` alone.
///
/// Expected behavior:
/// - the first run completes after two attempts, which ended at its start and 1.5 seconds later, the second with no failure;
/// - the second run fails after three attempts, each `shop.busy`, which ended at its start, 1.5 seconds later and 4.5 seconds later.
#[test]
fn an_attempt_is_answered_by_its_number_and_past_the_list_by_its_last() {
    let busy = json!({"error": {"type": "shop.busy", "message": "The desk is closed.", "retryable": true}});
    for (answers, status, ended) in [
        (
            json!([busy, {"output": {"refund_id": "r1"}}]),
            "completed",
            vec![START, "2000-01-01T00:00:01.5Z"],
        ),
        (
            json!([busy]),
            "failed",
            vec![START, "2000-01-01T00:00:01.5Z", "2000-01-01T00:00:04.5Z"],
        ),
    ] {
        let record = record_of(&rehearsed(&json!({
            "event": {"cents": 500},
            "stand_ins": {"refund": {"attempts": answers}}
        })));
        assert_eq!(record["run"]["status"], status);
        let attempts = attempts(&record, "refund");
        assert_eq!(
            (attempts.iter())
                .map(|attempt| attempt["ended_at"].clone())
                .collect::<Vec<_>>(),
            ended.into_iter().map(Value::from).collect::<Vec<_>>()
        );
        let failed = (attempts.iter())
            .map(|attempt| attempt["failure"]["type"].clone())
            .collect::<Vec<_>>();
        assert_eq!(
            failed.last(),
            Some(if status == "completed" {
                &Value::Null
            } else {
                &busy["error"]["type"]
            })
        );
    }
}

/// An `error` of a type with which the engine fails an attempt settles the attempt as a failure that the engine made, which the machine takes as it stands, and never as one that a worker gave, which the machine would judge (scenario §2, machine §2).
///
/// Scenario: `thin` is rehearsed with 500 cents and `refund`'s stand-in `failure.violated`, whose details are a violation, saying that no other attempt could help. A worker's `failure.violated` names a type that the kind does not state, so the machine would fail its attempt with a `failure.violated` of its own that describes it.
///
/// Expected behavior:
/// - the run fails after one attempt, whose failure is the stand-in's, as it stands.
#[test]
fn an_error_that_the_engine_makes_is_taken_as_it_stands() {
    let error = json!({
        "type": "failure.violated",
        "message": "m",
        "retryable": false,
        "details": {"at": "/a", "expected": "a text", "found": "number"}
    });
    let record = record_of(&rehearsed(&json!({
        "event": {"cents": 500},
        "stand_ins": {"refund": {"error": error}}
    })));
    assert_eq!(record["run"]["status"], "failed");
    let attempts = attempts(&record, "refund");
    assert_eq!(attempts.len(), 1);
    assert_eq!(attempts[0]["failure"], error);
}

/// A node with no stand-in is answered from its kind's first example, and one with neither a stand-in nor an example stops the rehearsal as `unanswered` at the step that asked for its work, which compares nothing: its record holds the job open and not handed out (scenario §2, §6).
///
/// Scenario: `thin` is rehearsed with 500 cents and no stand-in, expecting `failed`: once beside a manifest of `shop.refund` with an example, and once beside one with none.
///
/// Expected behavior:
/// - with the example, the run completes, and `refund` emitted the example's output; the difference of `status` is found;
/// - without, the rehearsal stops as `unanswered` at `refund`, with no difference, and the record's run is `running`, with `refund`'s job open and not handed out.
#[test]
fn a_node_is_answered_from_its_example_or_the_rehearsal_stops_unanswered() {
    let more = scenario(&json!({"event": {"cents": 500}, "expect": {"status": "failed"}}));
    let with_example = rehearse(&fitted_to(&thin(), Example::Given, &more)).unwrap();
    let record = record_of(&with_example);
    let refunded = (record["tokens"].as_array().unwrap().iter())
        .find(|token| token["node"] == "refund")
        .map(|token| token["payload"].clone());
    assert_eq!(refunded, Some(json!({"refund_id": "r0"})));
    let Rehearsed::Ended {
        scenario: _,
        record: _,
        differences,
    } = with_example
    else {
        panic!("{with_example:?}");
    };
    assert_eq!(differences.len(), 1);

    let without = rehearse(&fitted_to(&thin(), Example::None, &more)).unwrap();
    let record = record_of(&without);
    let Rehearsed::Unanswered {
        scenario: _,
        node,
        record: _,
        differences,
    } = without
    else {
        panic!("{without:?}");
    };
    assert_eq!((node.0.as_str(), differences.len()), ("refund", 0));
    assert_eq!(record["run"]["status"], "running");
    let open = record["run"]["open"].as_array().unwrap();
    assert_eq!(
        (
            open.len(),
            &open[0]["open"],
            &open[0]["node"],
            &open[0]["handed_out"]
        ),
        (1, &json!("job"), &json!("refund"), &json!(false))
    );
}

/// What is due soonest goes first, and of two that are due at one instant, the one that was owed first: what a step's commands call for is owed in their order, which is the document's (scenario §4, machine §6).
///
/// Scenario: a start and two waits after it, `a` and `b`, in that order, are rehearsed: with `a` of 60 seconds and `b` of 30, and with both of 60.
///
/// Expected behavior:
/// - the waits emit in the order `b`, `a` where `b` is sooner, and `a`, `b` where both are due at one instant.
#[test]
fn what_is_due_soonest_goes_first_and_at_one_instant_what_was_owed_first() {
    for (a_seconds, b_seconds, first) in [(60, 30, "b"), (60, 60, "a")] {
        let fitted = fitted_to(
            &waits(a_seconds, b_seconds, Guarded::No),
            Example::None,
            &scenario(&json!({})),
        );
        let record = record_of(&rehearse(&fitted).unwrap());
        let order = (tokens(&record).into_iter())
            .map(|(node, _)| node)
            .filter(|node| node != "start")
            .collect::<Vec<_>>();
        let second = if first == "a" { "b" } else { "a" };
        assert_eq!(order, [first, second]);
    }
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
        let rehearsed = rehearsed(&json!({"event": {"cents": 5}, "expect": {"status": expected}}));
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

/// What this build does not carry out is answered once and whole, and nothing is rehearsed: what the machine refuses of the graph at the start, then each arrival, which the machine takes none of yet.
///
/// Scenario: a start and two waits after it are rehearsed, the edge to the second holding a guard, and two arrivals, a request to stop and another after 5 seconds.
///
/// Expected behavior:
/// - the rehearsal is not carried out, for the edge's guard, then the arrival at `/arrivals/0` and the one at `/arrivals/1`.
#[test]
fn what_this_build_does_not_carry_out_is_answered_whole() {
    let fitted = fitted_to(
        &waits(60, 60, Guarded::Yes),
        Example::None,
        &scenario(&json!({"arrivals": [{"stop": {}}, {"after_seconds": 5, "stop": {}}]})),
    );
    let Err(NotRehearsed::NotCarriedOut(things)) = rehearse(&fitted) else {
        panic!("rehearsed");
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
        Some(&[arrival("/arrivals/0"), arrival("/arrivals/1")][..])
    );
}

/// Law N1: the same scenario, the same result. Each scenario of this suite that a rehearsal gives a result for is rehearsed twice, and the two results are the same in their canonical form (scenario §7).
///
/// Scenario: the scenarios of the tests above, each read, fitted and rehearsed twice.
///
/// Expected behavior:
/// - each pair of results is the same, byte for byte.
#[test]
fn the_same_scenario_gives_the_same_result() {
    let busy = json!({"error": {"type": "shop.busy", "message": "m", "retryable": true}});
    let scenarios = [
        (
            thin(),
            Example::None,
            json!({"event": {"cents": 5}, "expect": {"status": "failed"}}),
        ),
        (
            thin(),
            Example::None,
            json!({"at": "2026-12-21T09:30:00Z", "event": {"cents": 5}}),
        ),
        (thin(), Example::None, json!({})),
        (
            thin(),
            Example::None,
            json!({"event": {"cents": 500}, "stand_ins": {"refund": {"attempts": [busy]}}}),
        ),
        (thin(), Example::Given, json!({"event": {"cents": 500}})),
        (thin(), Example::None, json!({"event": {"cents": 500}})),
        (waits(60, 60, Guarded::No), Example::None, json!({})),
    ];
    for (document, example, more) in scenarios {
        let [first, second] = [(), ()].map(|()| {
            let rehearsed = rehearse(&fitted_to(&document, example, &scenario(&more))).unwrap();
            canonical::canonical(&serde_json::to_value(rehearsed).unwrap()).unwrap()
        });
        assert_eq!(first, second, "{more}");
    }
}
