// SPDX-License-Identifier: Apache-2.0
//! Each way in which the firing of a mounted process closes on `failed` (foundations §2.3, machine §5.3, errors §4): the error that it closes with, the token that holds it, and what answers for it, an edge on `failed` or the node's `on_error: continue`, or nothing, which fails the run with an error that names the node.

use runs::state::TokenId;
use runs::{ArrivalId, Ended, Error, Made, Occurrence, Settled, Settlement, Status};
use serde_json::{Map, Value, json};

use super::{asked, cancel, pack, token};
use crate::settlements::{Again, failure};
use crate::{attempt_settled_as, emitted, ended, graph_beside, reached, started, step, succeeded};

/// What closes `pack` on `failed`: an occurrence once it runs, or its configuration as it starts.
#[derive(Clone)]
enum Closed {
    /// This occurrence.
    By(Occurrence),
    /// This `order_id`, as the node writes it.
    AtItsStart(Value),
}

/// A way in which `pack` closes on `failed`: its name, what closes it, and the error that it closes with, whole but for its message.
type Way = (&'static str, Closed, Value);

/// Returns the violation of `error_type` at `at`, where `expected` was expected and `found` found, as an error's `type` and `details`.
fn violated(error_type: &str, at: &str, expected: &str, found: &str) -> Value {
    json!({"type": error_type, "details": {"at": at, "expected": expected, "found": found}})
}

/// Returns each way in which the attempt at `pack`'s work settles and closes it on `failed`.
fn settling() -> Vec<Way> {
    let settled = |settled| Closed::By(attempt_settled_as("pack", 1, settled));
    let given = |error_type: &str| {
        let failure = failure(error_type, &Value::Null, Again::May);
        settled(Settled::Given(Settlement::Failure(failure)))
    };
    let lost = Made::new(failure("attempt.lost", &Value::Null, Again::May)).unwrap();
    vec![
        (
            "a failure of the kind's, which may be tried again",
            given("shop.busy"),
            json!({"type": "shop.busy"}),
        ),
        (
            "a failure that the kind does not state",
            given("shop.closed"),
            violated(
                "failure.violated",
                "/type",
                "one of [\"shop.bad\",\"shop.busy\",\"attempt.crashed\",\"secret.not_found\",\"connection.not_found\",\"given.violated\"]",
                "string",
            ),
        ),
        (
            "a failure that the engine made",
            settled(Settled::Made(lost)),
            json!({"type": "attempt.lost"}),
        ),
        (
            "nothing, while the firing is open",
            settled(Settled::Nothing),
            json!({"type": "closing.missing"}),
        ),
        (
            "a result, which such work does not give",
            settled(Settled::Given(Settlement::Result(json!({"boxes": 2})))),
            json!({"type": "closing.missing"}),
        ),
    ]
}

/// Returns each way in which an emission closes `pack` on `failed`.
fn emitting() -> Vec<Way> {
    let emission = |payload: Value| Closed::By(emitted("pack", "e-1", "failed", payload));
    let bad = json!({"type": "shop.bad", "message": "m", "details": {"why": "late"}});
    vec![
        (
            "an emission of an error of the kind's",
            emission(bad),
            json!({"type": "shop.bad", "details": {"why": "late"}}),
        ),
        (
            "an emission of an error of another type",
            emission(json!({"type": "attempt.lost", "message": "m"})),
            violated(
                "emission.violated",
                "/type",
                "one of [\"shop.bad\",\"shop.busy\"]",
                "string",
            ),
        ),
        (
            "an emission of an error whose details do not pass",
            emission(json!({"type": "shop.bad", "message": "m", "details": {}})),
            violated(
                "emission.violated",
                "/details/why",
                "this key, which is required",
                "missing",
            ),
        ),
        (
            "an emission of what is no error",
            emission(json!({"type": "shop.busy", "message": "m", "retryable": true})),
            violated(
                "emission.violated",
                "/retryable",
                "no key of this name",
                "boolean",
            ),
        ),
        (
            "an emission on `packed` that does not pass",
            Closed::By(emitted("pack", "e-1", "packed", json!({"boxes": "two"}))),
            violated("emission.violated", "/boxes", "an integer", "string"),
        ),
    ]
}

/// Returns each way in which `pack` closes on `failed` as it starts, its configuration failing.
fn starting() -> Vec<Way> {
    vec![
        (
            "an expression of the configuration that fails",
            Closed::AtItsStart(json!({"$expr": "$number(\"x\")"})),
            json!({"type": "expression.failed", "details": {"position": "/nodes/1/with/order_id"}}),
        ),
        (
            "a configuration that does not pass",
            Closed::AtItsStart(json!({"$expr": "input.count"})),
            violated("config.violated", "/order_id", "text", "number"),
        ),
    ]
}

/// Returns what `error` names, the `nodes` of its `details`, where it is `run.unanswered_failure`.
#[track_caller]
fn unanswered(error: &Error) -> Value {
    assert_eq!(error.error_type.0, "run.unanswered_failure");
    let mut details = error.details.clone().unwrap();
    let nodes = details.remove("nodes").unwrap();
    assert_eq!(details, Map::new());
    nodes
}

/// A run that ends with a node whose firing failed and a mounted process that closed on `failed`, neither answered for, fails with one error that names both (foundations §2.3, errors §3.3).
///
/// Scenario: a start, and after it at once `pack` and then `bad`, a transform whose expression fails, in that order in the document; an emission closes `pack` on `failed`.
///
/// Expected behavior:
/// - the run goes on after `bad` failed, and fails with `run.unanswered_failure` once `pack` closed;
/// - its `details` hold `nodes` alone: `pack` and then `bad`, the document's order and not that of their ids.
#[test]
fn an_unanswered_failure_names_the_closed_process_beside_the_failed_firing() {
    let bad =
        json!({"id": "bad", "kind": "transform@1", "with": {"value": {"$expr": "$number(\"x\")"}}});
    let document = json!({
        "kinegraph": 1,
        "name": "packing",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "pack", "kind": "shop.pack@1", "with": {"order_id": "o1"}},
            bad
        ],
        "edges": [{"from": "start", "to": "pack"}, {"from": "start", "to": "bad"}]
    });
    let graph = graph_beside(&document, &[pack()]);
    let start = step(&graph, None, &started("start", json!({}))).unwrap();
    assert_eq!(start.state.status, Status::Running);

    let busy = json!({"type": "shop.busy", "message": "m"});
    let last = step(
        &graph,
        Some(&start.state),
        &emitted("pack", "e-1", "failed", busy),
    );

    let last = last.unwrap();
    let Some(Ended::Failed { error }) = ended(&last) else {
        panic!("{:?}", last.commands);
    };
    assert_eq!(unanswered(error), json!(["pack", "bad"]));
}

/// A mounted process closes on `failed` with the error of whatever failed, which is no failure of the firing, and the run fails with `run.unanswered_failure` where nothing answers for it: neither an edge on `failed`, which carries the error on, nor the node's `on_error: continue` (foundations §2.3, machine §5.3, errors §4).
///
/// Scenario: each way of [`settling`], [`emitting`] and [`starting`] in which `pack` closes on `failed`, in a run of a start and `pack`, where nothing else is; where a transform `sent` is after it on `packed`, which answers for no closing on `failed`; where a transform `told` of `steps.pack.output` is after it on `failed`; and where `pack` says `on_error: continue`.
///
/// Expected behavior:
/// - each ends the firing as succeeded with `failed` alone active, by one token on `failed` that holds the error: its type and its `details` as the row says, and nothing beside them but a message;
/// - the token's id is the arrival's where an emission closed the firing, and the firing's where the machine did;
/// - the work is asked for once at the most, never again, whatever a failure says of another attempt, and not where the configuration fails; and `cancel` is asked where an emission closed it, and nowhere else;
/// - the run ends in that step: failed with `run.unanswered_failure`, which names `pack`, where nothing answers, an edge on `packed` or none, and else completed, with `told` holding the error where the edge carries it.
#[test]
fn each_closing_on_failed_is_answered_by_an_edge_or_by_continue_or_fails_the_run() {
    let ways = [settling(), emitting(), starting()].concat();
    for (way, closed, error) in ways {
        for answer in ["nothing", "an edge on `packed`", "an edge", "continue"] {
            let case = format!("{way}, answered by {answer}");
            let order_id = match &closed {
                Closed::By(_) => json!("o1"),
                Closed::AtItsStart(order_id) => order_id.clone(),
            };
            let mut node =
                json!({"id": "pack", "kind": "shop.pack@1", "with": {"order_id": order_id}});
            let mut nodes = vec![json!({"id": "start", "kind": "on_start@1"})];
            let mut edges = vec![json!({"from": "start", "to": "pack"})];
            if answer == "continue" {
                node["on_error"] = json!("continue");
            }
            nodes.push(node);
            if answer == "an edge on `packed`" {
                nodes.push(json!({"id": "sent", "kind": "transform@1", "with": {"value": 1}}));
                edges.push(json!({"from": "pack", "port": "packed", "to": "sent"}));
            }
            if answer == "an edge" {
                nodes.push(json!({"id": "told", "kind": "transform@1", "with": {"value": {"$expr": "steps.pack.output"}}}));
                edges.push(json!({"from": "pack", "port": "failed", "to": "told"}));
            }
            let document =
                json!({"kinegraph": 1, "name": "packing", "nodes": nodes, "edges": edges});
            let graph = graph_beside(&document, &[pack()]);
            let start = step(&graph, None, &started("start", json!({"count": 1}))).unwrap();
            let (last, id, cancels) = match &closed {
                Closed::AtItsStart(_) => (start, TokenId::Firing, false),
                Closed::By(occurrence) => {
                    assert_eq!(asked(&start).len(), 1, "{case}");
                    let last = step(&graph, Some(&start.state), occurrence).unwrap();
                    match occurrence {
                        Occurrence::Emitted(_) => {
                            let id = ArrivalId("e-1".to_owned());
                            (last, TokenId::Arrival(id), true)
                        }
                        Occurrence::Started(_)
                        | Occurrence::AttemptSettled {
                            key: _,
                            settlement: _,
                        }
                        | Occurrence::TimerFired { key: _ }
                        | Occurrence::Message(_) => (last, TokenId::Firing, false),
                    }
                }
            };
            assert_eq!(asked(&last), Vec::<&runs::Attempt>::new(), "{case}");
            assert_eq!(last.commands.contains(&cancel("pack")), cancels, "{case}");
            assert_eq!(
                reached(&last.state, "pack"),
                &succeeded(&["failed"]),
                "{case}"
            );
            let mut written = last.state.tokens[1].payload.clone();
            assert_eq!(last.state.tokens[1], token(id, "failed", written.clone()));
            let message = written.as_object_mut().unwrap().remove("message");
            assert!(message.is_some_and(|message| message.is_string()), "{case}");
            assert_eq!(written, error, "{case}");
            match (answer, ended(&last)) {
                ("nothing" | "an edge on `packed`", Some(Ended::Failed { error })) => {
                    assert_eq!(unanswered(error), json!(["pack"]), "{case}");
                    assert_eq!(last.state.status, Status::Failed, "{case}");
                }
                ("an edge" | "continue", Some(Ended::Completed { output: _ })) => {}
                (_, other) => panic!("{case}: {other:?}"),
            }
            if answer == "an edge" {
                let told = &last.state.tokens[2];
                assert_eq!(told.node.0, "told", "{case}");
                assert_eq!(told.payload["value"]["type"], error["type"], "{case}");
            }
        }
    }
}
