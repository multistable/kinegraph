// SPDX-License-Identifier: Apache-2.0
//! A switch, against kinds §2, document §4, foundations §2.2 and §2.3 and errors §3.1: the ports that its cases' guards make active under each mode, its default port, what it emits and what the nodes after it read, and a guard that cannot be evaluated.

use std::collections::BTreeSet;

use graphs::{EngineErrorType, Name};
use kinegraph_machine::root_tag;
use runs::{Firing, Reached, State, Status, Token, TokenId};
use serde_json::{Value, json};

use crate::{document, graph, started, step};

/// Returns the firing that `node` has reached in the run of `state`.
fn reached<'s>(state: &'s State, node: &str) -> &'s Reached {
    &state.firings[&Firing {
        node: Name(node.to_owned()),
        tag: root_tag(),
    }]
}

/// Returns a firing that succeeded with `ports` active.
fn succeeded(ports: &[&str]) -> Reached {
    Reached::Succeeded {
        active: ports.iter().map(|port| Name((*port).to_owned())).collect(),
    }
}

/// Returns the tokens that `node` emitted in the run of `state`, in the log's order.
fn tokens<'s>(state: &'s State, node: &str) -> Vec<&'s Token> {
    (state.tokens.iter())
        .filter(|token| token.node.0 == node)
        .collect()
}

/// Returns the token that the switch `c` emits on `port`, whose payload lists `active`.
fn token(port: &str, active: &[&str]) -> Token {
    Token {
        id: TokenId::Firing,
        node: Name("c".to_owned()),
        port: Name(port.to_owned()),
        tag: root_tag(),
        payload: json!({"active_ports": active}),
    }
}

/// Returns the state after the start of a run with `input` of a document of a start, the switch `c` after it, whose configuration is `with`, and a transform after each of `ports`, named `after_<port>`, on that port of `c`, whose value is what it reads of `c`.
fn switched(with: &Value, ports: &[&str], input: Value) -> State {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "c", "kind": "switch@1", "with": with}),
    ];
    let mut edges = vec![json!({"from": "start", "to": "c"})];
    for port in ports {
        let after = format!("after_{port}");
        nodes.push(json!({"id": after, "kind": "transform@1", "with": {"value": {"$expr": "steps.c.output"}}}));
        edges.push(json!({"from": "c", "port": port, "to": after}));
    }
    let graph = graph(&document(&Value::from(nodes), &Value::from(edges), None));
    step(&graph, None, &started("start", input)).unwrap().state
}

/// Returns the configuration of a switch of three cases, `a` whose guard is false, then `b` and `c` whose guards hold, with `d` as its default port, under `mode`.
fn three_cases(mode: &str) -> Value {
    json!({
        "cases": [
            {"port": "a", "when": {"$expr": "input.n > 5"}},
            {"port": "b", "when": {"$expr": "input.n > 1"}},
            {"port": "c", "when": {"op": "equals", "subject": "input.n", "value": 2}}
        ],
        "default_port": "d",
        "mode": mode
    })
}

/// Under `first_match`, which a switch is where it says no mode, the first case whose guard holds makes its port active, and the switch emits on it an object whose one key, `active_ports`, lists it; every edge that leaves another port is not taken, so the node after it is skipped.
///
/// Scenario: a switch of three cases, `a` whose guard `input.n > 5` is false, `b` whose guard `input.n > 1` holds and `c` whose predicate `input.n` equals 2 holds, with `d` its default port, written once with `first_match` and once with no mode; a transform after each port; the run starts with the input `{"n": 2}`.
///
/// Expected behavior:
/// - the switch has succeeded with `b` active, and its one token is `{"active_ports": ["b"]}` on `b`;
/// - the transform after `b` emits `{"value": {"active_ports": ["b"]}}`, and those after `a`, `c` and `d` are skipped;
/// - the run completes.
#[test]
fn under_first_match_the_first_case_that_holds_makes_its_port_active() {
    let mut no_mode = three_cases("first_match");
    no_mode.as_object_mut().unwrap().remove("mode");
    for with in [three_cases("first_match"), no_mode] {
        let state = switched(&with, &["a", "b", "c", "d"], json!({"n": 2}));
        assert_eq!(reached(&state, "c"), &succeeded(&["b"]), "{with}");
        assert_eq!(tokens(&state, "c"), [&token("b", &["b"])]);
        assert_eq!(
            tokens(&state, "after_b")[0].payload,
            json!({"value": {"active_ports": ["b"]}})
        );
        for skipped in ["after_a", "after_c", "after_d"] {
            assert_eq!(reached(&state, skipped), &Reached::Skipped, "{skipped}");
        }
        assert_eq!(state.status, Status::Completed);
    }
}

/// Under `all_matches`, every case whose guard holds makes its port active, and the switch emits on each, in the order of its cases, an object that lists them all.
///
/// Scenario: the switch of `under_first_match_the_first_case_that_holds_makes_its_port_active` under `all_matches`, with the input `{"n": 2}`.
///
/// Expected behavior:
/// - the switch has succeeded with `b` and `c` active, and emits `{"active_ports": ["b", "c"]}` on `b`, then on `c`;
/// - the transforms after `b` and `c` each emit `{"value": {"active_ports": ["b", "c"]}}`, and those after `a` and `d` are skipped.
#[test]
fn under_all_matches_every_case_that_holds_makes_its_port_active() {
    let state = switched(
        &three_cases("all_matches"),
        &["a", "b", "c", "d"],
        json!({"n": 2}),
    );
    assert_eq!(reached(&state, "c"), &succeeded(&["b", "c"]));
    assert_eq!(
        tokens(&state, "c"),
        [&token("b", &["b", "c"]), &token("c", &["b", "c"])]
    );
    for after in ["after_b", "after_c"] {
        assert_eq!(
            tokens(&state, after)[0].payload,
            json!({"value": {"active_ports": ["b", "c"]}}),
            "{after}"
        );
    }
    for skipped in ["after_a", "after_d"] {
        assert_eq!(reached(&state, skipped), &Reached::Skipped, "{skipped}");
    }
}

/// Where no case's guard holds, the default port is active; where none holds and no default is stated, no port is active, the switch has succeeded and emitted nothing, and every edge that leaves it is not taken.
///
/// Scenario: the switch of `under_first_match_the_first_case_that_holds_makes_its_port_active`, under each mode, with the input `{"n": 0}`; and the same switch with no default port and no transform after `d`.
///
/// Expected behavior:
/// - under each mode, the switch has succeeded with `d` active, emits `{"active_ports": ["d"]}` on `d`, and the transform after `d` alone fires;
/// - with no default, the switch has succeeded with no port active and emitted no token, the transforms after it are skipped, and the run completes.
#[test]
fn where_no_case_holds_the_default_port_is_active_or_none_is() {
    for mode in ["first_match", "all_matches"] {
        let state = switched(&three_cases(mode), &["a", "b", "c", "d"], json!({"n": 0}));
        assert_eq!(reached(&state, "c"), &succeeded(&["d"]), "{mode}");
        assert_eq!(tokens(&state, "c"), [&token("d", &["d"])]);
        assert_eq!(reached(&state, "after_d"), &succeeded(&["main"]));
        for skipped in ["after_a", "after_b", "after_c"] {
            assert_eq!(reached(&state, skipped), &Reached::Skipped, "{skipped}");
        }
    }
    let mut no_default = three_cases("first_match");
    no_default.as_object_mut().unwrap().remove("default_port");
    let state = switched(&no_default, &["a", "b", "c"], json!({"n": 0}));
    assert_eq!(
        reached(&state, "c"),
        &Reached::Succeeded {
            active: BTreeSet::new()
        }
    );
    assert_eq!(tokens(&state, "c"), Vec::<&Token>::new());
    for skipped in ["after_a", "after_b", "after_c"] {
        assert_eq!(reached(&state, skipped), &Reached::Skipped, "{skipped}");
    }
    assert_eq!(state.status, Status::Completed);
}

/// A case's guard reads what an expression of its node reads: the input, the nodes before it, `now`, the run and its space; a predicate reads each of its subjects as a path from those sources, a missing one included, by its own evaluator (document §4).
///
/// Scenario: a start, a transform `t` whose value is `{"total": 7}`, and a switch after it under `all_matches` with cases whose guards read `t`'s output by an expression and by a predicate, the run's space, `now`, an `and` of two predicates over the input, one whose subject is missing tested with `not_exists`, and a predicate `equals` over a missing subject, each on a port of its own with a transform after it; the run starts with the input `{"tier": "gold"}`.
///
/// Expected behavior:
/// - the switch has succeeded with every port active but that of the predicate over the missing subject, and lists them in the order of its cases.
#[test]
fn a_case_s_guard_reads_what_its_node_reads_by_expression_or_predicate() {
    let cases = json!([
        {"port": "total", "when": {"$expr": "steps.t.output.value.total = 7"}},
        {"port": "subject", "when": {"op": "greater_than", "subject": "steps.t.output.value.total", "value": 6}},
        {"port": "space", "when": {"$expr": "space = \"shop\""}},
        {"port": "now", "when": {"$expr": "$exists(now)"}},
        {"port": "joined", "when": {"op": "and", "conditions": [
            {"op": "equals", "subject": "input.tier", "value": "gold"},
            {"op": "not_exists", "subject": "input.missing"}
        ]}},
        {"port": "missing", "when": {"op": "equals", "subject": "input.missing", "value": 1}}
    ]);
    let ports = ["total", "subject", "space", "now", "joined", "missing"];
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "t", "kind": "transform@1", "with": {"value": {"total": 7}}}),
        json!({"id": "c", "kind": "switch@1", "with": {"cases": cases, "mode": "all_matches"}}),
    ];
    let mut edges = vec![
        json!({"from": "start", "to": "t"}),
        json!({"from": "t", "to": "c"}),
    ];
    for port in ports {
        let after = format!("after_{port}");
        nodes.push(json!({"id": after, "kind": "transform@1", "with": {"value": 1}}));
        edges.push(json!({"from": "c", "port": port, "to": after}));
    }
    let graph = graph(&document(&Value::from(nodes), &Value::from(edges), None));
    let state = step(&graph, None, &started("start", json!({"tier": "gold"})))
        .unwrap()
        .state;
    let active = ["total", "subject", "space", "now", "joined"];
    assert_eq!(reached(&state, "c"), &succeeded(&active));
    assert_eq!(
        tokens(&state, "c")[0].payload,
        json!({"active_ports": active})
    );
}

/// A guard that cannot be evaluated is neither true nor false: it fails the switch, with `expression.failed` at the guard, and the switch emits nothing (foundations §2.2, errors §3.1). Under `first_match` a guard after the first case that holds is not read, so it fails nothing.
///
/// Scenario: switches whose second case's guard fails as it runs (`$number("x") = 1`), gives a number (`input.n`), and gives no value (`input.none`), each first with a first case that does not hold under `first_match` and under `all_matches`, then with a first case that holds under `first_match`; a transform after each port; the run starts with the input `{"n": 2}`.
///
/// Expected behavior:
/// - where the second guard is read, the switch fails with `expression.failed`, whose `details` are `{"position": "/nodes/1/with/cases/1/when"}`, emits nothing, and the transforms after it are upstream failed; the run fails with `run.unanswered_failure`;
/// - where the first case holds under `first_match`, the switch has succeeded with its port active.
#[test]
fn a_guard_that_cannot_be_evaluated_or_gives_no_boolean_fails_the_switch() {
    for guard in ["$number(\"x\") = 1", "input.n", "input.none"] {
        for (first, mode, fails) in [
            ("false", "first_match", true),
            ("false", "all_matches", true),
            ("true", "first_match", false),
        ] {
            let with = json!({
                "cases": [
                    {"port": "a", "when": {"$expr": first}},
                    {"port": "b", "when": {"$expr": guard}}
                ],
                "mode": mode
            });
            let state = switched(&with, &["a", "b"], json!({"n": 2}));
            let said = format!("{guard}, {first}, {mode}");
            if !fails {
                assert_eq!(reached(&state, "c"), &succeeded(&["a"]), "{said}");
                continue;
            }
            let Reached::Failed { error } = reached(&state, "c") else {
                panic!("{said}: the switch fails");
            };
            assert_eq!(
                EngineErrorType::of(&error.error_type),
                Some(EngineErrorType::ExpressionFailed),
                "{said}"
            );
            assert_eq!(
                error.details.as_ref(),
                json!({"position": "/nodes/1/with/cases/1/when"}).as_object()
            );
            assert!(tokens(&state, "c").is_empty(), "{said}");
            for after in ["after_a", "after_b"] {
                assert_eq!(reached(&state, after), &Reached::UpstreamFailed, "{said}");
            }
            assert_eq!(state.status, Status::Failed, "{said}");
        }
    }
}
