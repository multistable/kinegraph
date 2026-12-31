// SPDX-License-Identifier: Apache-2.0
//! Item 4 of scenario §6: each stand-in, held to its node (scenario §2, errors §5).

use check::{Effect, Graph, Node, Shape};
use found::Found;
use graphs::{EngineErrorType, Name};
use kinegraph_rehearsal::{Beside, NotRead, fit, read};
use kinegraph_rehearsals::Unfit;
use kinegraph_runs::{Failure, Made, NotMade, Violation};
use machine::{details_violated, past_the_bound};
use serde_json::{Value, json};
use validator::Validator;

use crate::{fitted, pointer, scenario, unfit};

/// Returns the failure of `error_type`, with `details` where they are some, saying that no other attempt could help.
#[cfg(test)]
fn failure(error_type: &str, details: Option<Value>) -> Value {
    saying(error_type, details, Again::MayNot, None)
}

/// What a failure says of another attempt: that it could help, or that it could not.
#[cfg(test)]
#[derive(Clone, Copy, Debug)]
enum Again {
    May,
    MayNot,
}

/// Returns the failure of `error_type`, with `details` where they are some, saying of another attempt what `again` says, and naming the wait of `wait` seconds where it is some.
#[cfg(test)]
fn saying(error_type: &str, details: Option<Value>, again: Again, wait: Option<u64>) -> Value {
    let retryable = match again {
        Again::May => true,
        Again::MayNot => false,
    };
    let mut error = json!({"type": error_type, "message": "It failed.", "retryable": retryable});
    if let Some(details) = details {
        error["details"] = details;
    }
    if let Some(wait) = wait {
        error["retry_after_seconds"] = json!(wait);
    }
    json!({"error": error})
}

/// Returns the effect `refund` of [`crate::returns`], in `graph`, its checked graph.
#[cfg(test)]
fn refund_in(graph: &Graph) -> &Effect {
    let Some(Shape::Effect(effect)) = graph.node(&Name("refund".to_owned())).map(Node::shape)
    else {
        panic!("`returns` holds the effect `refund`");
    };
    effect
}

/// Returns the failure that `answer`'s `error` writes.
#[cfg(test)]
fn failure_of(answer: &Value) -> Failure {
    serde_json::from_value(answer["error"].clone()).unwrap()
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

/// A receive takes no stand-in: what it emits is what a message holds, and a message is an arrival (scenario §2, §3).
///
/// Scenario: a scenario of a document of a start, a transform after it, and `asked`, a receive with a transform after it, has a stand-in of `emits` for `asked`.
///
/// Expected behavior:
/// - it is refused with `stand_in_not_taken` at `/stand_ins/asked`.
#[test]
fn a_receive_takes_no_stand_in() {
    let document = json!({
        "kinegraph": 1,
        "name": "nudged",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "sent", "kind": "transform@1", "with": {"value": 1}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "told", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "start", "to": "sent"}, {"from": "asked", "to": "told"}]
    })
    .to_string();
    let scenario = json!({
        "scenario": 1,
        "name": "a nudge",
        "document": "nudged.json",
        "stand_ins": {"asked": {"emits": [{"port": "main", "payload": {}}]}}
    });
    let beside = Beside {
        document: Some(&document),
        lock_file: None,
    };
    let Err(NotRead::Refused(refusal)) = fit(read(&scenario.to_string()).unwrap(), beside) else {
        panic!("the scenario fits");
    };
    assert_eq!(
        refusal.reasons,
        [Unfit::StandInNotTaken {
            at: pointer("/stand_ins/asked")
        }]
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

/// An effect's `output` is held to a value's bound, as the run holds a result, and one past it is refused (scenario §6 item 4, bounds §1).
///
/// Scenario: under a `main` that takes any member beside a text `refund_id`, `refund`'s stand-in answers `{"refund_id": "r1", "t": …}`, whose text of 1,048,551 letters makes it 1,048,576 bytes, then one of a letter more; and `{"refund_id": "r1", "v": …}`, whose object `v` nests 127 deep, so that the output nests 128 deep, then 128 deep, so that it nests 129.
///
/// Expected behavior:
/// - the output of 1,048,576 bytes, and the one 128 deep, fit;
/// - the larger is refused with `payload_refused` at `/stand_ins/refund/output`, its violation at the whole output, found an object, and expecting the bound that the output does not pass, in the words that `machine::past_the_bound` gives of the same output: the bound of a value's size in its canonical form; and the deeper alike, expecting the bound of how deep a value nests.
#[test]
fn an_effect_s_output_past_a_value_s_bound_is_refused() {
    let answering = |output: Value| json!({"stand_ins": {"refund": {"output": output}}});
    let text = |letters: usize| json!({"refund_id": "r1", "t": "a".repeat(letters)});
    let nested = |depth: usize| {
        let v = (1..depth).fold(json!({}), |inner, _| json!({"a": inner}));
        json!({"refund_id": "r1", "v": v})
    };
    assert_eq!(
        serde_json::to_vec(&text(1_048_551)).unwrap().len(),
        1_048_576
    );
    let refused = |output: &Value| {
        let expected = past_the_bound(output).unwrap().expected;
        vec![Unfit::PayloadRefused {
            at: pointer("/stand_ins/refund/output"),
            violation: violation("", &expected, Found::Object),
        }]
    };
    assert_eq!(
        unfit(&scenario(&answering(text(1_048_551)))),
        Vec::<Unfit>::new()
    );
    assert_eq!(
        unfit(&scenario(&answering(text(1_048_552)))),
        refused(&text(1_048_552))
    );
    assert_eq!(
        unfit(&scenario(&answering(nested(127)))),
        Vec::<Unfit>::new()
    );
    assert_eq!(
        unfit(&scenario(&answering(nested(128)))),
        refused(&nested(128))
    );
}

/// An effect's `error` names an error type that an attempt of its node can fail with, of the kinds that errors §5 says: a type of every kind's, or one that its kind states; never `connection.not_found`, since the check refuses a kind that states `connection` in this build, so no checked kind takes one; and never a type of no kind, such as one whose last column of errors §3.1 is empty (scenario §2, errors §5).
///
/// Scenario: `refund`'s attempts answer, in this order: `shop.busy`, which its kind states; `shop.closed`, which it does not; `attempt.timed_out`, of every kind; `connection.not_found`, with the details that its type states; and `attempt.no_runner`, `run.stalled` and `config.violated`, with a violation, of no kind.
///
/// Expected behavior:
/// - it is refused, with no violation, at the `error` of `shop.closed`, `connection.not_found`, `attempt.no_runner`, `run.stalled` and `config.violated`, under `/stand_ins/refund/attempts`, in the answers' order;
/// - `shop.busy` and `attempt.timed_out` pass.
#[test]
fn an_effect_s_error_is_of_a_type_that_its_attempt_can_fail_with() {
    let answers = [
        failure("shop.busy", None),
        failure("shop.closed", None),
        saying("attempt.timed_out", None, Again::May, None),
        failure("connection.not_found", Some(json!({"name": "desk"}))),
        failure("attempt.no_runner", None),
        failure("run.stalled", None),
        failure(
            "config.violated",
            Some(json!({"at": "/order_id", "expected": "text", "found": "number"})),
        ),
    ];
    let attempts = json!({"stand_ins": {"refund": {"attempts": answers}}});
    assert_eq!(
        unfit(&scenario(&attempts)),
        [1, 3, 4, 5, 6].map(|index| Unfit::ErrorRefused {
            at: pointer(&format!("/stand_ins/refund/attempts/{index}/error")),
            violation: None,
        })
    );
}

/// An effect's `error`, of a type that its attempt can fail with, is refused with the violation of its details that the machine gives for a run's failure, `details_violated`, and with none where the machine finds none: the reader states no details of its own (errors §1, §4). An `error` of a type that a failure that the engine made may name is judged so too, and before what its row says of another attempt, so details that do not pass are refused and never reach what builds such a failure.
///
/// Scenario: `refund`'s attempts answer, in this order: `shop.refused` with no details, though its kind states them; `shop.busy` with details, though it states none; `shop.refused` whose `reason` is 5; `shop.refused` with a text `reason`; `given.violated` with no details, though errors §3.1 states them for its type; `given.violated` with a violation; `result.violated` with no details, though errors §3.1 states a violation; `attempt.lost` and `attempt.no_worker` each with details, though their rows state none; `attempt.timed_out` with details, saying too that no other attempt could help, which its row does not let it say; and `failure.violated` with details that are no violation, whose `expected` is a number.
///
/// Expected behavior:
/// - the machine finds a violation of the details of each answer but the fourth and the sixth;
/// - the scenario is refused at each of those nine answers' `error`, under `/stand_ins/refund/attempts`, in the answers' order, with the machine's violation, and at no other: the `attempt.timed_out` with the violation of its details, not of its word on another attempt; and no answer reaches a fault of the program's own.
#[test]
fn an_effect_s_error_is_refused_with_the_machine_s_violation_of_its_details() {
    let reason = |reason: Value| Some(json!({"reason": reason}));
    let answers = [
        failure("shop.refused", None),
        failure("shop.busy", Some(json!({"why": "closed"}))),
        failure("shop.refused", reason(json!(5))),
        failure("shop.refused", reason(json!("late"))),
        failure("given.violated", None),
        failure(
            "given.violated",
            Some(json!({"at": "/order_id", "expected": "text", "found": "number"})),
        ),
        failure("result.violated", None),
        saying(
            "attempt.lost",
            Some(json!({"why": "gone"})),
            Again::May,
            None,
        ),
        saying(
            "attempt.no_worker",
            Some(json!({"why": "busy"})),
            Again::May,
            None,
        ),
        saying(
            "attempt.timed_out",
            Some(json!({"why": "late"})),
            Again::MayNot,
            None,
        ),
        saying(
            "failure.violated",
            Some(json!({"at": "/a", "expected": 5, "found": "string"})),
            Again::May,
            None,
        ),
    ];
    let graph = fitted(&scenario(&json!({})))
        .unwrap()
        .revision
        .graph()
        .clone();
    let effect = refund_in(&graph);
    let violations = (answers.iter())
        .map(|answer| details_violated(effect.manifested(), &failure_of(answer).error))
        .collect::<Vec<_>>();
    assert_eq!(
        violations.iter().map(Option::is_some).collect::<Vec<_>>(),
        [
            true, true, true, false, true, false, true, true, true, true, true
        ]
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

/// An effect's `error` of a type with which the engine fails an attempt settles as a failure that the engine made, so it says of another attempt what its type's row says: `retryable` as the row has it and no wait, but for `failure.violated`, whose row leaves both to the failure (scenario §2, errors §3.1). What is refused is described in the validator's words, as `const` and a schema that is `false` would refuse it.
///
/// Scenario: `refund`'s attempts answer, for each of `attempt.lost`, `attempt.timed_out`, `attempt.no_worker` and `result.violated`, whose rows allow another attempt, the last with a violation as its details: saying that another attempt could help; that none could; that one could after 30 seconds; and that none could after 30 seconds. Then `failure.violated`, with a violation, saying that none could, that one could, and that one could after 30 seconds.
///
/// Expected behavior:
/// - each of the four saying that another attempt could help, with no wait, passes, and so does each `failure.violated`;
/// - each saying that none could is refused at its `error`, with the violation at `/retryable` that the validator gives `false` against `{"const": true}`;
/// - each naming a wait and saying that another could help is refused at its `error`, with the violation at `/retry_after_seconds` that the validator gives `30` against the schema `false`;
/// - nothing else is refused, in the answers' order.
#[test]
fn an_error_that_the_engine_makes_says_of_another_attempt_what_its_row_says() {
    let words = |schema: Value, value: Value, at: &str| {
        let unmet = Validator::new(&schema).unwrap().unmet(&value);
        violation(at, &unmet[0].expectation(), unmet[0].found)
    };
    let not_retryable = words(json!({"const": true}), json!(false), "/retryable");
    let waiting = words(json!(false), json!(30), "/retry_after_seconds");
    let mut answers = Vec::new();
    let mut refused = Vec::new();
    for error_type in [
        "attempt.lost",
        "attempt.timed_out",
        "attempt.no_worker",
        "result.violated",
    ] {
        let details = (error_type == "result.violated")
            .then(|| json!({"at": "/refund_id", "expected": "text", "found": "number"}));
        for (again, wait, violation) in [
            (Again::May, None, None),
            (Again::MayNot, None, Some(&not_retryable)),
            (Again::May, Some(30), Some(&waiting)),
            (Again::MayNot, Some(30), Some(&not_retryable)),
        ] {
            if let Some(violation) = violation {
                refused.push(Unfit::ErrorRefused {
                    at: pointer(&format!(
                        "/stand_ins/refund/attempts/{}/error",
                        answers.len()
                    )),
                    violation: Some(violation.clone()),
                });
            }
            answers.push(saying(error_type, details.clone(), again, wait));
        }
    }
    let violated = json!({"at": "/result", "expected": "an object", "found": "array"});
    for (again, wait) in [
        (Again::MayNot, None),
        (Again::May, None),
        (Again::May, Some(30)),
    ] {
        answers.push(saying(
            "failure.violated",
            Some(violated.clone()),
            again,
            wait,
        ));
    }
    let attempts = json!({"stand_ins": {"refund": {"attempts": answers}}});
    assert_eq!(unfit(&scenario(&attempts)), refused);
}

/// An effect's `error` of a type that a worker gives settles as a failure that a worker gave, and says either of another attempt, with a wait or none, as a worker's does (scenario §2, errors §4).
///
/// Scenario: `refund`'s attempts answer `attempt.crashed`, which a library makes, and `shop.busy`, which its kind states, each saying that another attempt could help, that none could, and that one could after 30 seconds.
///
/// Expected behavior:
/// - nothing is refused.
#[test]
fn an_error_that_a_worker_gives_says_either_of_another_attempt() {
    let answers: Vec<Value> = ["attempt.crashed", "shop.busy"]
        .into_iter()
        .flat_map(|error_type| {
            [
                (Again::May, None),
                (Again::MayNot, None),
                (Again::May, Some(30)),
            ]
            .map(|(again, wait)| saying(error_type, None, again, wait))
        })
        .collect();
    let attempts = json!({"stand_ins": {"refund": {"attempts": answers}}});
    assert_eq!(unfit(&scenario(&attempts)), []);
}

/// The machine's judge of an error's details and what builds a failure that the engine made agree on the details of every type that such a failure may name, so the reader, which asks the second only where the first passes, never meets the fault of their disagreeing.
///
/// Scenario: each error type that a failure that the engine made may name, as a failure that says of another attempt what its row says, with each of: no details; a violation; a violation at the whole value, at an escaped key, and with each of the seven words of what was found; and, as faulty details, an object with no members, a violation with a member beside its three, one whose `at` is no pointer, one whose `at` escapes nothing, one whose `found` is no word of a kind, and one whose `expected` is a number.
///
/// Expected behavior:
/// - for each, the machine finds no violation of the details exactly where what builds the failure does not refuse them for its details.
#[test]
fn the_machine_and_a_made_failure_agree_on_its_details() {
    let graph = fitted(&scenario(&json!({})))
        .unwrap()
        .revision
        .graph()
        .clone();
    let effect = refund_in(&graph);
    let one = |at: &str, found: &str| json!({"at": at, "expected": "text", "found": found});
    let mut beside = one("/a", "string");
    beside["note"] = json!(1);
    let mut details = vec![
        None,
        Some(one("/refund_id", "number")),
        Some(one("", "missing")),
        Some(one("/a~0b~1c", "object")),
        Some(json!({})),
        Some(beside),
        Some(one("refund_id", "string")),
        Some(one("/a~2", "string")),
        Some(one("/a", "thing")),
        Some(json!({"at": "/a", "expected": 5, "found": "string"})),
    ];
    details.extend(
        [
            "null", "boolean", "number", "string", "array", "object", "missing",
        ]
        .map(|found| Some(one("/a", found))),
    );
    for engine_type in EngineErrorType::ALL
        .into_iter()
        .filter(|engine_type| engine_type.in_a_made_failure())
    {
        let again = match engine_type.another_attempt() {
            Some(graphs::AnotherAttempt::NotAllowed) => Again::MayNot,
            Some(graphs::AnotherAttempt::Allowed | graphs::AnotherAttempt::AsTheFailureSaid)
            | None => Again::May,
        };
        for details in &details {
            let failure = failure_of(&saying(
                &engine_type.to_string(),
                details.clone(),
                again,
                None,
            ));
            assert_eq!(
                details_violated(effect.manifested(), &failure.error).is_none(),
                Made::new(failure) != Err(NotMade::NotItsDetails),
                "{engine_type} {details:?}"
            );
        }
    }
}
