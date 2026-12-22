// SPDX-License-Identifier: Apache-2.0
//! A run's start and what its first step fires, against machine §5.1, §5.10 and §6, document §5 and §6, and kinds §2 and §7.

use std::collections::BTreeSet;

use graphs::Name;
use kinegraph_machine::{finish_key, root_tag};
use runs::state::TokenId;
use runs::{Command, Edition, Ended, Firing, Reached, RunId, State, Status, Token};
use serde_json::{Value, json};

use crate::{digest, graph, now, started, step};

/// Returns the state's firing of the node `node` under the root tag.
fn reached<'s>(state: &'s State, node: &str) -> &'s Reached {
    &state.firings[&Firing {
        node: Name(node.to_owned()),
        tag: root_tag(),
    }]
}

/// Returns a firing that succeeded and made `main` active.
fn succeeded() -> Reached {
    Reached::Succeeded {
        active: BTreeSet::from([Name("main".to_owned())]),
    }
}

/// Returns the tokens' nodes, in the log's order.
fn emitted(state: &State) -> Vec<&str> {
    state
        .tokens
        .iter()
        .map(|token| token.node.0.as_str())
        .collect()
}

/// The trigger that a start names fires and emits on `main` the event and the instant at which it took it; the other triggers settle as skipped, and the edges that leave them are not taken.
///
/// Scenario: a document of two triggers, `a` and `b`, each with a transform after it, starts from `a` with the event `{"order": 7}`.
///
/// Expected behavior:
/// - `a` has succeeded on `main`, and its token, the log's first, is `{"event": {"order": 7}, "matched_at": "2026-12-21T09:30:00Z"}` on `main` under the root tag, the step's `now` as the instant;
/// - `b` is skipped, so the transform after it is skipped too, and the one after `a` has succeeded.
#[test]
fn a_start_fires_its_trigger_and_skips_the_others() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "two-ways-in",
        "nodes": [
            {"id": "a", "kind": "on_start@1"},
            {"id": "b", "kind": "on_start@1"},
            {"id": "after_a", "kind": "transform@1", "with": {"value": 1}},
            {"id": "after_b", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "a", "to": "after_a"}, {"from": "b", "to": "after_b"}]
    }));
    let state = step(&graph, None, &started("a", json!({"order": 7})))
        .unwrap()
        .state;
    assert_eq!(reached(&state, "a"), &succeeded());
    assert_eq!(
        state.tokens[0],
        Token {
            id: TokenId::Firing,
            node: Name("a".to_owned()),
            port: Name("main".to_owned()),
            tag: root_tag(),
            payload: json!({"event": {"order": 7}, "matched_at": "2026-12-21T09:30:00Z"}),
        }
    );
    assert_eq!(reached(&state, "b"), &Reached::Skipped);
    assert_eq!(reached(&state, "after_b"), &Reached::Skipped);
    assert_eq!(reached(&state, "after_a"), &succeeded());
}

/// A transform emits on `main` an object whose one key, `value`, holds its value.
///
/// Scenario: a start and a transform whose value is the literal list `[true, "x", {"k": null}]`.
///
/// Expected behavior:
/// - the transform's token is `{"value": [true, "x", {"k": null}]}` on `main`, and its firing has succeeded on `main`.
#[test]
fn a_transform_emits_its_value_as_an_object_of_one_key() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "one-value",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "value", "kind": "transform@1", "with": {"value": [true, "x", {"k": null}]}}
        ],
        "edges": [{"from": "start", "to": "value"}]
    }));
    let state = step(&graph, None, &started("start", json!({})))
        .unwrap()
        .state;
    let token = &state.tokens[1];
    assert_eq!(
        (token.node.0.as_str(), token.port.0.as_str()),
        ("value", "main")
    );
    assert_eq!(token.payload, json!({"value": [true, "x", {"k": null}]}));
    assert_eq!(reached(&state, "value"), &succeeded());
}

/// A run of literal transforms completes in the step that starts it, and that step asks `finish` alone, with the document's output.
///
/// Scenario: a start, two transforms in a chain, and the output `{"ok": true}`, started at an instant with the input `{"order": 7}`.
///
/// Expected behavior:
/// - the step's one command is `finish`, under the key of the run's end, as completed with the output;
/// - the state is of edition 1, the revision's digest, the run's id, space, trigger and input, and started at the instant;
/// - every firing has succeeded, and the run's status is completed.
#[test]
fn a_run_of_literal_transforms_completes_with_its_output() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "chain",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "first", "kind": "transform@1", "with": {"value": 1}},
            {"id": "second", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "start", "to": "first"}, {"from": "first", "to": "second"}],
        "output": {"ok": true}
    }));
    let run = RunId("r1".to_owned());
    let step = step(&graph, None, &started("start", json!({"order": 7}))).unwrap();
    assert_eq!(
        step.commands,
        [Command::Finish {
            key: finish_key(&run),
            ended: Ended::Completed {
                output: json!({"ok": true})
            }
        }]
    );
    let state = step.state;
    assert_eq!(
        (
            state.edition,
            &state.revision,
            &state.run,
            state.space.as_str(),
            state.trigger.0.as_str(),
            &state.input,
            state.started_at
        ),
        (
            Edition::One,
            &digest(),
            &run,
            "shop",
            "start",
            &json!({"order": 7}),
            now()
        )
    );
    for node in ["start", "first", "second"] {
        assert_eq!(reached(&state, node), &succeeded(), "{node}");
    }
    assert_eq!(state.status, Status::Completed);
}

/// A run whose document leaves its output out completes with an empty object.
///
/// Scenario: a start and one transform, and no `output`.
///
/// Expected behavior:
/// - the step's `finish` says completed, with the output `{}`.
#[test]
fn an_output_left_out_is_an_empty_object() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "no-output",
        "nodes": [{"id": "start", "kind": "on_start@1"}, {"id": "value", "kind": "transform@1", "with": {"value": 1}}],
        "edges": [{"from": "start", "to": "value"}]
    }));
    let commands = step(&graph, None, &started("start", json!({})))
        .unwrap()
        .commands;
    assert_eq!(
        commands,
        [Command::Finish {
            key: finish_key(&RunId("r1".to_owned())),
            ended: Ended::Completed {
                output: Value::Object(serde_json::Map::new())
            }
        }]
    );
}

/// A join that is not satisfied, with no in-edge failed, skips its node; one that is satisfied fires it.
///
/// Scenario: two triggers, `a` and `b`, with a transform after each, and two transforms after both: `all` with the join `all_success`, `any` with `any_success`. The run starts from `a`.
///
/// Expected behavior:
/// - `all` is skipped, since the edge from the transform after `b` is not taken;
/// - `any` has succeeded, since the edge from the transform after `a` is taken.
#[test]
fn a_join_that_is_not_satisfied_skips_its_node() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "two-joins",
        "nodes": [
            {"id": "a", "kind": "on_start@1"},
            {"id": "b", "kind": "on_start@1"},
            {"id": "from_a", "kind": "transform@1", "with": {"value": 1}},
            {"id": "from_b", "kind": "transform@1", "with": {"value": 2}},
            {"id": "all", "kind": "transform@1", "join": "all_success", "with": {"value": 3}},
            {"id": "any", "kind": "transform@1", "join": "any_success", "with": {"value": 4}}
        ],
        "edges": [
            {"from": "a", "to": "from_a"},
            {"from": "b", "to": "from_b"},
            {"from": "from_a", "to": "all"},
            {"from": "from_b", "to": "all"},
            {"from": "from_a", "to": "any"},
            {"from": "from_b", "to": "any"}
        ]
    }));
    let state = step(&graph, None, &started("a", json!({}))).unwrap().state;
    assert_eq!(reached(&state, "all"), &Reached::Skipped);
    assert_eq!(reached(&state, "any"), &succeeded());
}

/// A step takes the nodes that are ready in the document's order, pass after pass, so a node fires as soon as what it reads has settled, and two that are ready together fire in the document's order.
///
/// Scenario: a start, then `late`, written first, which reads `early`, written last, which reads the start; and a second document of a start with `x` and then `y` after it.
///
/// Expected behavior:
/// - the first log is the start's token, then `early`'s, then `late`'s;
/// - the second log is the start's token, then `x`'s, then `y`'s.
#[test]
fn ready_nodes_fire_in_the_document_s_order_as_each_becomes_ready() {
    let reads_ahead = graph(&json!({
        "kinegraph": 1,
        "name": "reads-ahead",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "late", "kind": "transform@1", "with": {"value": 1}},
            {"id": "early", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "start", "to": "early"}, {"from": "early", "to": "late"}]
    }));
    let state = step(&reads_ahead, None, &started("start", json!({})))
        .unwrap()
        .state;
    assert_eq!(emitted(&state), ["start", "early", "late"]);
    let side_by_side = graph(&json!({
        "kinegraph": 1,
        "name": "side-by-side",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "x", "kind": "transform@1", "with": {"value": 1}},
            {"id": "y", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "start", "to": "x"}, {"from": "start", "to": "y"}]
    }));
    let state = step(&side_by_side, None, &started("start", json!({})))
        .unwrap()
        .state;
    assert_eq!(emitted(&state), ["start", "x", "y"]);
}
