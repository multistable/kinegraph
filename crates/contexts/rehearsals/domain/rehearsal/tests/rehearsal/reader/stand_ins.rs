// SPDX-License-Identifier: Apache-2.0
//! Item 4 of scenario §6: each stand-in, held to its node (scenario §2, errors §5).

use check::{Node, Shape};
use found::Found;
use graphs::Name;
use kinegraph_rehearsals::Unfit;
use kinegraph_runs::{Failure, Violation};
use machine::details_violated;
use serde_json::{Value, json};

use crate::{fitted, pointer, scenario, unfit};

/// Returns the failure of `error_type`, with `details` where they are some.
#[cfg(test)]
fn failure(error_type: &str, details: Option<Value>) -> Value {
    let mut error = json!({"type": error_type, "message": "It failed.", "retryable": false});
    if let Some(details) = details {
        error["details"] = details;
    }
    json!({"error": error})
}

/// Returns the violation at `at` that expected `expected` and found `found`.
#[cfg(test)]
fn violation(at: &str, expected: &str, found: Found) -> Violation {
    Violation {
        at: pointer(at),
        expected: expected.to_owned(),
        found,
    }
}

/// A stand-in is for a node that the document has and that takes one, in the shape of its node's work (scenario §2).
///
/// Scenario: a scenario has stand-ins for `again`, a trigger; `after`, a transform; `ghost`, which `returns` lacks; `pause`, a wait; and `refund`, an effect, which it gives `emits`.
///
/// Expected behavior:
/// - it is refused, by node in the order of their ids, with `stand_in_not_taken` at `/stand_ins/after` and at `/stand_ins/again`, `unknown_node` at `/stand_ins/ghost`, `stand_in_not_taken` at `/stand_ins/pause`, and `stand_in_of_another_shape` at `/stand_ins/refund`.
#[test]
fn a_stand_in_is_for_a_node_that_takes_one_in_its_shape() {
    let stand_ins = json!({"stand_ins": {
        "again": {"output": {}},
        "after": {"attempts": [{"output": {}}]},
        "ghost": {"output": {}},
        "pause": {"emits": []},
        "refund": {"emits": [{"port": "main", "payload": {"refund_id": "r1"}}]}
    }});
    assert_eq!(
        unfit(&scenario(&stand_ins)),
        [
            Unfit::StandInNotTaken {
                at: pointer("/stand_ins/after")
            },
            Unfit::StandInNotTaken {
                at: pointer("/stand_ins/again")
            },
            Unfit::UnknownNode {
                at: pointer("/stand_ins/ghost")
            },
            Unfit::StandInNotTaken {
                at: pointer("/stand_ins/pause")
            },
            Unfit::StandInOfAnotherShape {
                at: pointer("/stand_ins/refund")
            },
        ]
    );
}

/// An effect's `output` passes the schema of `main`, as the check works it out for the node (scenario §2, types §2.2).
///
/// Scenario: `refund`'s stand-in is one answer, `{"output": {"refund_id": 5}}`; and then its attempts answer `{"refund_id": "r1"}`, `{}` and `{"refund_id": "r2"}`.
///
/// Expected behavior:
/// - the one answer is refused with `payload_refused` at `/stand_ins/refund/output`, its violation at `/refund_id`, expected text, found a number;
/// - of the attempts, the second alone is refused, at `/stand_ins/refund/attempts/1/output`, its violation at `/refund_id`, which is required.
#[test]
fn an_effect_s_output_passes_the_schema_of_main() {
    let one = json!({"stand_ins": {"refund": {"output": {"refund_id": 5}}}});
    assert_eq!(
        unfit(&scenario(&one)),
        [Unfit::PayloadRefused {
            at: pointer("/stand_ins/refund/output"),
            violation: violation("/refund_id", "text", Found::Number),
        }]
    );
    let attempts = json!({"stand_ins": {"refund": {"attempts": [
        {"output": {"refund_id": "r1"}},
        {"output": {}},
        {"output": {"refund_id": "r2"}}
    ]}}});
    assert_eq!(
        unfit(&scenario(&attempts)),
        [Unfit::PayloadRefused {
            at: pointer("/stand_ins/refund/attempts/1/output"),
            violation: violation("/refund_id", "this key, which is required", Found::Missing),
        }]
    );
}

/// An effect's `error` names an error type that an attempt of its node can fail with, of the kinds that errors §5 says: a type of every kind's, or one that its kind states; never `connection.not_found`, since the check refuses a kind that states `connection` in this build, so no checked kind takes one; and never a type of no kind (scenario §2, errors §5).
///
/// Scenario: `refund`'s attempts answer, in this order: `shop.busy`, which its kind states; `shop.closed`, which it does not; `attempt.timed_out`, of every kind; `connection.not_found`, with the details that its type states; and `attempt.no_runner` and `run.stalled`, of no kind.
///
/// Expected behavior:
/// - it is refused, with no violation, at the `error` of `shop.closed`, `connection.not_found`, `attempt.no_runner` and `run.stalled`, under `/stand_ins/refund/attempts`, in the answers' order;
/// - `shop.busy` and `attempt.timed_out` pass.
#[test]
fn an_effect_s_error_is_of_a_type_that_its_attempt_can_fail_with() {
    let answers = [
        failure("shop.busy", None),
        failure("shop.closed", None),
        failure("attempt.timed_out", None),
        failure("connection.not_found", Some(json!({"name": "desk"}))),
        failure("attempt.no_runner", None),
        failure("run.stalled", None),
    ];
    let attempts = json!({"stand_ins": {"refund": {"attempts": answers}}});
    assert_eq!(
        unfit(&scenario(&attempts)),
        [1, 3, 4, 5].map(|index| Unfit::ErrorRefused {
            at: pointer(&format!("/stand_ins/refund/attempts/{index}/error")),
            violation: None,
        })
    );
}

/// An effect's `error`, of a type that its attempt can fail with, is refused with the violation of its details that the machine gives for a run's failure, `details_violated`, and with none where the machine finds none: the reader states no details of its own (errors §1, §4).
///
/// Scenario: `refund`'s attempts answer, in this order: `shop.refused` with no details, though its kind states them; `shop.busy` with details, though it states none; `shop.refused` whose `reason` is 5; `shop.refused` with a text `reason`; `config.violated` with no details, though errors §3.1 states them for its type; and `config.violated` with a violation.
///
/// Expected behavior:
/// - the machine finds a violation of the first, second, third and fifth answers' details, and none of the others';
/// - the scenario is refused at each of those four answers' `error`, under `/stand_ins/refund/attempts`, in the answers' order, with the machine's violation, and at no other.
#[test]
fn an_effect_s_error_is_refused_with_the_machine_s_violation_of_its_details() {
    let reason = |reason: Value| Some(json!({"reason": reason}));
    let answers = [
        failure("shop.refused", None),
        failure("shop.busy", Some(json!({"why": "closed"}))),
        failure("shop.refused", reason(json!(5))),
        failure("shop.refused", reason(json!("late"))),
        failure("config.violated", None),
        failure(
            "config.violated",
            Some(json!({"at": "/order_id", "expected": "text", "found": "number"})),
        ),
    ];
    let graph = fitted(&scenario(&json!({}))).unwrap().graph;
    let Some(Shape::Effect(effect)) = graph.node(&Name("refund".to_owned())).map(Node::shape)
    else {
        panic!("`returns` holds the effect `refund`");
    };
    let violations = (answers.iter())
        .map(|answer| {
            let failure: Failure = serde_json::from_value(answer["error"].clone()).unwrap();
            details_violated(effect, &failure.error)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        violations.iter().map(Option::is_some).collect::<Vec<_>>(),
        [true, true, true, false, true, false]
    );
    let machine_s = (violations.into_iter().enumerate())
        .filter_map(|(index, violation)| {
            violation.map(|violation| Unfit::ErrorRefused {
                at: pointer(&format!("/stand_ins/refund/attempts/{index}/error")),
                violation: Some(violation),
            })
        })
        .collect::<Vec<_>>();
    let attempts = json!({"stand_ins": {"refund": {"attempts": answers}}});
    assert_eq!(unfit(&scenario(&attempts)), machine_s);
}
