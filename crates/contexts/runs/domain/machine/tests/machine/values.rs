// SPDX-License-Identifier: Apache-2.0
//! A run that reads its values, against document §4 and §6, kinds §2, types §2.6, errors §3.1 and §3.3 and foundations §2.3: a transform's value that holds expressions, what each expression reads, an expression that fails, and the output, worked out as the run completes.

use std::time::Duration;

use graphs::EngineErrorType;
use runs::{Ended, Error, Occurrence, Reached, State, Status};
use serde_json::{Value, json};

use crate::{document, ended, graph, now, reached, started, step, step_at, wait_timer};

/// Returns the payload that `node` emitted in the run of `state`, where it emitted one.
fn emitted<'s>(state: &'s State, node: &str) -> Option<&'s Value> {
    (state.tokens.iter())
        .find(|token| token.node.0 == node)
        .map(|token| &token.payload)
}

/// Asserts that `error` is of `error_type`, with `details`.
fn is(error: &Error, error_type: EngineErrorType, details: &Value) {
    assert_eq!(EngineErrorType::of(&error.error_type), Some(error_type));
    assert_eq!(error.details.as_ref(), details.as_object());
}

/// A transform's value is worked out over what it reads: each expression gives its value in its place, a member or an item whose expression gives none is left out, and a transform whose whole value is an expression that gives none emits an object with no key (kinds §2, types §2.6).
///
/// Scenario: a start with the input `{"cents": 150, "order_id": "o1"}`, and three transforms after it: `t`, whose value is an object of an expression, a list with an expression that gives no value between two literals, a member whose expression gives no value, and another expression; `none`, whose value is an expression that gives no value; and `whole`, whose value is `input.cents`.
///
/// Expected behavior:
/// - `t` emits `{"value": {"total": 300, "items": [1, 3], "id": "o1"}}`;
/// - `none` emits `{}`, and `whole` `{"value": 150}`;
/// - the run completes in the step that starts it.
#[test]
fn a_transform_emits_what_its_value_gives() {
    let value = json!({
        "total": {"$expr": "input.cents * 2"},
        "items": [1, {"$expr": "input.none"}, 3],
        "note": {"$expr": "input.none"},
        "id": {"$expr": "input.order_id"}
    });
    let graph = graph(&document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "t", "kind": "transform@1", "with": {"value": value}},
            {"id": "none", "kind": "transform@1", "with": {"value": {"$expr": "input.none"}}},
            {"id": "whole", "kind": "transform@1", "with": {"value": {"$expr": "input.cents"}}}
        ]),
        &json!([{"from": "start", "to": "t"}, {"from": "start", "to": "none"}, {"from": "start", "to": "whole"}]),
        None,
    ));
    let input = json!({"cents": 150, "order_id": "o1"});
    let made = step(&graph, None, &started("start", input)).unwrap();
    assert_eq!(
        emitted(&made.state, "t"),
        Some(&json!({"value": {"total": 300, "items": [1, 3], "id": "o1"}}))
    );
    assert_eq!(emitted(&made.state, "none"), Some(&json!({})));
    assert_eq!(emitted(&made.state, "whole"), Some(&json!({"value": 150})));
    assert_eq!(made.state.status, Status::Completed);
}

/// A node's expression reads each source that it is given, and no other: the input, each node before it, the time of the step, the run and its space; and a read of the whole of what it reads from gives those sources alone (document §4).
///
/// Scenario: a start, a wait `hold` of a minute after it, a transform `beside` after the start, and a transform `b` after the wait, whose value reads each source. The run starts at 09:30, and the wait's timer fires an hour later, at 10:30.
///
/// Expected behavior:
/// - `b` emits the input; the start's event; the wait's `waited_seconds`, 60; of the wait, that it succeeded, was not skipped nor upstream failed, and has a null error; `now` as 10:30, the step's; the run's id, its revision, its start at 09:30 and its depth, 0; the space `shop`; the five sources, in document §4's order; and the nodes before it, `start` and `hold`, without `beside`.
#[test]
fn a_node_s_expression_reads_each_source_that_it_is_given() {
    let value = json!({
        "input": {"$expr": "input"},
        "event": {"$expr": "steps.start.output.event"},
        "held": {"$expr": "steps.hold.output.waited_seconds"},
        "phases": {"$expr": "[steps.hold.successful, steps.hold.skipped, steps.hold.upstream_failed, steps.hold.error]"},
        "now": {"$expr": "now"},
        "run": {"$expr": "run"},
        "space": {"$expr": "space"},
        "sources": {"$expr": "$keys($)"},
        "steps": {"$expr": "$keys(steps)"}
    });
    let graph = graph(&document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "beside", "kind": "transform@1", "with": {"value": 1}},
            {"id": "b", "kind": "transform@1", "with": {"value": value}}
        ]),
        &json!([{"from": "start", "to": "hold"}, {"from": "start", "to": "beside"}, {"from": "hold", "to": "b"}]),
        None,
    ));
    let input = json!({"cents": 150});
    let waiting = step(&graph, None, &started("start", input.clone()))
        .unwrap()
        .state;
    let fired = Occurrence::TimerFired {
        key: wait_timer("hold"),
    };
    let made = step_at(
        &graph,
        Some(&waiting),
        &fired,
        now().later_by(Duration::from_hours(1)),
    )
    .unwrap();
    let revision = format!("sha256:{}", "a".repeat(64));
    assert_eq!(
        emitted(&made.state, "b"),
        Some(&json!({"value": {
            "input": input,
            "event": input,
            "held": 60,
            "phases": [true, false, false, null],
            "now": "2026-12-21T10:30:00Z",
            "run": {"id": "r1", "revision": revision, "started_at": "2026-12-21T09:30:00Z", "depth": 0},
            "space": "shop",
            "sources": ["input", "steps", "now", "run", "space"],
            "steps": ["start", "hold"]
        }}))
    );
}

/// A node's source says, of a node that was skipped and of one whose upstream failed, which of the two it is, each by its own field (document §4).
///
/// Scenario: two triggers, `start` and `other`, the run started from `start`, so that `other` is skipped; a transform `f` after `start` whose value `$number("x")` fails as it runs, and a transform `g` after `f`, whose upstream so fails; and a transform `r` that joins `other` and `g` by `all_done` and reads, of each, `skipped` and `upstream_failed`.
///
/// Expected behavior:
/// - `other` is skipped and `g` upstream failed;
/// - `r` emits `[true, false, false, true]`: `other` skipped and not upstream failed, and `g` not skipped and upstream failed.
#[test]
fn a_node_s_source_says_whether_it_was_skipped_or_its_upstream_failed() {
    let value = json!({"$expr": "[steps.other.skipped, steps.other.upstream_failed, steps.g.skipped, steps.g.upstream_failed]"});
    let graph = graph(&document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "other", "kind": "on_start@1"},
            {"id": "f", "kind": "transform@1", "with": {"value": {"$expr": "$number(\"x\")"}}},
            {"id": "g", "kind": "transform@1", "with": {"value": 1}},
            {"id": "r", "kind": "transform@1", "join": "all_done", "with": {"value": value}}
        ]),
        &json!([
            {"from": "start", "to": "f"},
            {"from": "f", "to": "g"},
            {"from": "other", "to": "r"},
            {"from": "g", "to": "r"}
        ]),
        None,
    ));
    let made = step(&graph, None, &started("start", json!({}))).unwrap();
    assert_eq!(reached(&made.state, "other"), &Reached::Skipped);
    assert_eq!(reached(&made.state, "g"), &Reached::UpstreamFailed);
    assert_eq!(
        emitted(&made.state, "r"),
        Some(&json!({"value": [true, false, false, true]}))
    );
}

/// A read of a node gives only what it emitted on a port that leads to the reader: a node that only another's `error` edge reaches reads no `output` of it, though that node emitted on `main` (types §2.2, rule 4). The check refuses a read of that `output`, so the node is read whole.
///
/// Scenario: a start, a transform `t` after it that says `on_error: continue` and succeeds, emitting `{"value": 1}` on `main`, which no edge leaves; and a transform `r` that only `t`'s `error` edge enters, under `all_done`, whose value reads `steps.t`, whole.
///
/// Expected behavior:
/// - `t` succeeds and `r` fires, since its one in-edge is not taken and `all_done` takes that;
/// - `r` emits `t`'s firing as its value, with no `output`: it succeeded, was neither skipped nor upstream failed, and has no error.
#[test]
fn a_node_reads_no_output_of_a_node_whose_error_edge_alone_leads_to_it() {
    let graph = graph(&document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "t", "kind": "transform@1", "on_error": "continue", "with": {"value": 1}},
            {"id": "r", "kind": "transform@1", "join": "all_done", "with": {"value": {"$expr": "steps.t"}}}
        ]),
        &json!([
            {"from": "start", "to": "t"},
            {"from": "t", "port": "error", "to": "r"}
        ]),
        None,
    ));
    let made = step(&graph, None, &started("start", json!({}))).unwrap();
    assert_eq!(emitted(&made.state, "t"), Some(&json!({"value": 1})));
    let firing =
        json!({"successful": true, "skipped": false, "upstream_failed": false, "error": null});
    assert_eq!(emitted(&made.state, "r"), Some(&json!({"value": firing})));
}

/// An expression that fails as it runs fails its transform's firing with `expression.failed`, at the expression's position; a firing that failed and that nothing answers for fails the run with `run.unanswered_failure`, and a node that says `on_error: continue` answers for its own (kinds §2, errors §3.1, §3.3, foundations §2.3).
///
/// Scenario: a start with the input `{"cents": "text"}`, a transform `f` after it whose value is `{"a": [1, {"$expr": "input.cents + 1"}]}`, and a literal transform `g` after `f`; started once as written, and once with `f` saying `on_error: continue`; and each again with `f`'s list opening with an expression that gives no value, `{"a": [{"$expr": "input.none"}, {"$expr": "input.cents + 1"}]}`, so that the position counts the items as the document writes them.
///
/// Expected behavior:
/// - `f` fails with `expression.failed`, whose `details` are `{"position": "/nodes/1/with/value/a/1"}`, and emits nothing; `g` is upstream failed;
/// - as written, the run fails with `run.unanswered_failure`, naming `f`;
/// - with `on_error: continue`, the run completes.
#[test]
fn an_expression_that_fails_fails_its_firing() {
    let failing = json!({"$expr": "input.cents + 1"});
    let lists = [
        json!([1, failing]),
        json!([{"$expr": "input.none"}, failing]),
    ];
    for (list, continues) in lists.iter().flat_map(|list| [(list, false), (list, true)]) {
        let mut f = json!({"id": "f", "kind": "transform@1", "with": {"value": {"a": list}}});
        if continues {
            f["on_error"] = json!("continue");
        }
        let graph = graph(&document(
            &json!([{"id": "start", "kind": "on_start@1"}, f, {"id": "g", "kind": "transform@1", "with": {"value": 1}}]),
            &json!([{"from": "start", "to": "f"}, {"from": "f", "to": "g"}]),
            None,
        ));
        let made = step(&graph, None, &started("start", json!({"cents": "text"}))).unwrap();
        let Reached::Failed { error } = reached(&made.state, "f") else {
            panic!("f fails");
        };
        is(
            error,
            EngineErrorType::ExpressionFailed,
            &json!({"position": "/nodes/1/with/value/a/1"}),
        );
        assert_eq!(emitted(&made.state, "f"), None);
        assert_eq!(reached(&made.state, "g"), &Reached::UpstreamFailed);
        match ended(&made) {
            Some(Ended::Failed { error }) if !continues => {
                is(
                    error,
                    EngineErrorType::RunUnansweredFailure,
                    &json!({"nodes": ["f"]}),
                );
            }
            Some(Ended::Completed { output: _ }) if continues => {}
            other => panic!("{continues}: {other:?}"),
        }
    }
}

/// A node reads the error of a firing that failed, and that the firing did not succeed and emitted nothing (document §4).
///
/// Scenario: a start, a transform `f` after it whose value is `$number("x")` and which says `on_error: continue`, and a transform `h` after the start and `f`, joined by `all_done`, which reads `f`'s error, whether it succeeded, and whether it emitted.
///
/// Expected behavior:
/// - `h` emits `{"value": {"type": "expression.failed", "position": "/nodes/1/with/value", "successful": false, "emitted": false}}`;
/// - the run completes.
#[test]
fn a_node_reads_the_error_of_a_firing_that_failed() {
    let graph = graph(&document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "f", "kind": "transform@1", "on_error": "continue", "with": {"value": {"$expr": "$number(\"x\")"}}},
            {"id": "h", "kind": "transform@1", "join": "all_done", "with": {"value": {
                "type": {"$expr": "steps.f.error.type"},
                "position": {"$expr": "steps.f.error.details.position"},
                "successful": {"$expr": "steps.f.successful"},
                "emitted": {"$expr": "$exists(steps.f.output)"}
            }}}
        ]),
        &json!([{"from": "start", "to": "f"}, {"from": "start", "to": "h"}, {"from": "f", "to": "h"}]),
        None,
    ));
    let made = step(&graph, None, &started("start", json!({}))).unwrap();
    assert_eq!(
        emitted(&made.state, "h"),
        Some(
            &json!({"value": {"type": "expression.failed", "position": "/nodes/1/with/value", "successful": false, "emitted": false}})
        )
    );
    assert_eq!(made.state.status, Status::Completed);
}

/// The output is worked out as the run completes, over the run's input and its nodes and nothing else: each expression gives its value in its place, and a member or an item that gives none is left out (document §6, types §2.6).
///
/// Scenario: a start with the input `{"cents": 150}`, a transform `amount` after it whose value is `input.cents`, and a transform `done` after that whose value is twice `amount`'s; the output reads `done`'s value, an input that is not there, in a list whether `amount` succeeded and an input that is not there, and the keys of the whole of what it reads.
///
/// Expected behavior:
/// - the run completes with the output `{"done": 300, "list": [true], "sources": ["input", "steps"]}`.
#[test]
fn a_run_completes_with_its_output_worked_out() {
    let graph = graph(&document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "amount", "kind": "transform@1", "with": {"value": {"$expr": "input.cents"}}},
            {"id": "done", "kind": "transform@1", "with": {"value": {"$expr": "steps.amount.output.value * 2"}}}
        ]),
        &json!([{"from": "start", "to": "amount"}, {"from": "amount", "to": "done"}]),
        Some(json!({
            "done": {"$expr": "steps.done.output.value"},
            "missing": {"$expr": "input.none"},
            "list": [{"$expr": "steps.amount.successful"}, {"$expr": "input.none"}],
            "sources": {"$expr": "$keys($)"}
        })),
    ));
    let made = step(&graph, None, &started("start", json!({"cents": 150}))).unwrap();
    assert_eq!(
        ended(&made),
        Some(&Ended::Completed {
            output: json!({"done": 300, "list": [true], "sources": ["input", "steps"]})
        })
    );
}

/// A run that would complete and whose output cannot be worked out fails with `run.no_output`, at the position of what could not be: an output that is an expression and gives no value, or an expression in it that fails; and a failure that nothing answered comes before it (foundations §2.3, errors §3.3).
///
/// Scenario: a start and a literal transform `t` after it, with the output `{"$expr": "input.none"}`; with `{"a": [{"$expr": "$number(\"x\")"}]}`; with `{"a": [{"$expr": "input.none"}, {"$expr": "$number(\"x\")"}]}`, whose first item gives no value; with `{"b": [fail, fail], "a": fail}`, each `fail` being `$number("x")`, written against the keys' order; with that output where `a` is the literal 1; and the second output again with `t` failing, as `$number("y")`.
///
/// Expected behavior:
/// - the first run fails with `run.no_output`, whose `details` are `{"position": "/output"}`;
/// - the second with `run.no_output` at `/output/a/0`;
/// - the third at `/output/a/1`, counting the items as the document writes them;
/// - the fourth at `/output/a`, and the fifth at `/output/b/0`: of several failures, the first is named, an object's members taken by their keys and a list's items in their order;
/// - the sixth with `run.unanswered_failure`, naming `t`.
#[test]
fn an_output_that_cannot_be_worked_out_fails_the_run() {
    let fail = json!({"$expr": "$number(\"x\")"});
    let failing = json!({"a": [fail]});
    let cases = [
        (
            json!(1),
            json!({"$expr": "input.none"}),
            EngineErrorType::RunNoOutput,
            json!({"position": "/output"}),
        ),
        (
            json!(1),
            failing.clone(),
            EngineErrorType::RunNoOutput,
            json!({"position": "/output/a/0"}),
        ),
        (
            json!(1),
            json!({"a": [{"$expr": "input.none"}, {"$expr": "$number(\"x\")"}]}),
            EngineErrorType::RunNoOutput,
            json!({"position": "/output/a/1"}),
        ),
        (
            json!(1),
            json!({"b": [fail, fail], "a": fail}),
            EngineErrorType::RunNoOutput,
            json!({"position": "/output/a"}),
        ),
        (
            json!(1),
            json!({"b": [fail, fail], "a": 1}),
            EngineErrorType::RunNoOutput,
            json!({"position": "/output/b/0"}),
        ),
        (
            json!({"$expr": "$number(\"y\")"}),
            failing,
            EngineErrorType::RunUnansweredFailure,
            json!({"nodes": ["t"]}),
        ),
    ];
    for (value, output, error_type, details) in cases {
        let graph = graph(&document(
            &json!([{"id": "start", "kind": "on_start@1"}, {"id": "t", "kind": "transform@1", "with": {"value": value}}]),
            &json!([{"from": "start", "to": "t"}]),
            Some(output),
        ));
        let made = step(&graph, None, &started("start", json!({}))).unwrap();
        let Some(Ended::Failed { error }) = ended(&made) else {
            panic!("the run fails");
        };
        is(error, error_type, &details);
        assert_eq!(made.state.status, Status::Failed);
    }
}

/// A read made through the whole of what an expression reads from names nothing by its keys, so the start takes it; it is evaluated over the sources that the reader is given and no others, and gives no value where it reaches what is not there, of a node's reader and of the output's (document §4, §6).
///
/// Scenario: a start, a literal transform `a` after it, a literal transform `beside` after the start, a transform `b` after `a`, and a literal transform `later` after `b`. `b`'s value reads, each through `$lookup` over the whole, the node ids under `steps`, `secrets`, and `later` under `steps`; and the keys of the whole. The output reads, each through `$lookup` over the whole, the node ids under `steps`, `secrets` and `now`; and the keys of the whole.
///
/// Expected behavior:
/// - the run starts and completes;
/// - `b` emits `{"value": {"steps": ["start", "a"], "sources": ["input", "steps", "now", "run", "space"]}}`: the nodes before it alone, and `secrets` and `later` left out, since each gives no value;
/// - the run's output is `{"steps": ["start", "a", "beside", "b", "later"], "sources": ["input", "steps"]}`: every node, and `secrets` and `now` left out, since the output is given neither.
#[test]
fn a_read_through_the_whole_reaches_only_what_its_reader_is_given() {
    let value = json!({
        "steps": {"$expr": "$keys($lookup($, \"steps\"))"},
        "secrets": {"$expr": "$lookup($, \"secrets\")"},
        "later": {"$expr": "$lookup($lookup($, \"steps\"), \"later\")"},
        "sources": {"$expr": "$keys($)"}
    });
    let output = json!({
        "steps": {"$expr": "$keys($lookup($, \"steps\"))"},
        "secrets": {"$expr": "$lookup($, \"secrets\")"},
        "now": {"$expr": "$lookup($, \"now\")"},
        "sources": {"$expr": "$keys($)"}
    });
    let graph = graph(&document(
        &json!([
            {"id": "start", "kind": "on_start@1"},
            {"id": "a", "kind": "transform@1", "with": {"value": 1}},
            {"id": "beside", "kind": "transform@1", "with": {"value": 1}},
            {"id": "b", "kind": "transform@1", "with": {"value": value}},
            {"id": "later", "kind": "transform@1", "with": {"value": 1}}
        ]),
        &json!([
            {"from": "start", "to": "a"},
            {"from": "start", "to": "beside"},
            {"from": "a", "to": "b"},
            {"from": "b", "to": "later"}
        ]),
        Some(output),
    ));
    let made = step(&graph, None, &started("start", json!({}))).unwrap();
    assert_eq!(made.state.status, Status::Completed);
    assert_eq!(
        emitted(&made.state, "b"),
        Some(&json!({"value": {
            "steps": ["start", "a"],
            "sources": ["input", "steps", "now", "run", "space"]
        }}))
    );
    assert_eq!(
        ended(&made),
        Some(&Ended::Completed {
            output: json!({
                "steps": ["start", "a", "beside", "b", "later"],
                "sources": ["input", "steps"]
            })
        })
    );
}
