// SPDX-License-Identifier: Apache-2.0
//! Item 4 of scenario §6 of a mounted process: its stand-in is a list of emissions, each held to a port that the node has and to what that port takes, an error on `failed` (scenario §2, errors §4, §5).

use found::Found;
use graphs::EngineErrorType;
use kinegraph_rehearsal::{Beside, NotRead, fit, read};
use kinegraph_rehearsals::Unfit;
use kinegraph_runs::Violation;
use machine::past_the_bound;
use serde_json::{Value, json};

use crate::{pack, packing, pointer};

/// Returns what the refusal of a scenario whose stand-in for `pack` is `stand_in` finds, fitted to a document of a start and `pack` after it, beside the manifest of its kind; none where it fits.
#[cfg(test)]
fn unfit(stand_in: &Value) -> Vec<Unfit> {
    let scenario = json!({
        "scenario": 1,
        "name": "an order",
        "document": "packing.json",
        "stand_ins": {"pack": stand_in}
    });
    let (document, lock_file) = (packing(), json!({"lock": 1, "kinds": [pack()]}).to_string());
    let beside = Beside {
        document: Some(&document),
        lock_file: Some(&lock_file),
    };
    match read(&scenario.to_string()).and_then(|scenario| fit(scenario, beside)) {
        Ok(_) => Vec::new(),
        Err(NotRead::Refused(refusal)) => refusal.reasons,
        Err(NotRead::Fault(fault)) => panic!("a fault of the program's own: {fault:?}"),
    }
}

/// Returns the `payload_refused` of the entry at `index` of `pack`'s stand-in, for the violation at `at` that expected `expected` and found `found`.
#[cfg(test)]
fn refused(index: usize, at: &str, expected: &str, found: Found) -> Unfit {
    Unfit::PayloadRefused {
        at: pointer(&format!("/stand_ins/pack/emits/{index}/payload")),
        violation: Violation {
            at: pointer(at),
            expected: expected.to_owned(),
            found,
        },
    }
}

/// A mounted process's stand-in is what it emits, and an answer of an effect's, alone or in a list, is of another shape (scenario §2). A list of no emission is one of its own.
///
/// Scenario: `pack`, a mounted process, is given the stand-ins `{"output": {"boxes": 2}}`, `{"attempts": [{"output": {"boxes": 2}}]}` and `{"emits": []}`.
///
/// Expected behavior:
/// - the first two are each refused with `stand_in_of_another_shape` at `/stand_ins/pack`, and the third fits.
#[test]
fn a_mounted_process_s_stand_in_is_a_list_of_emissions() {
    let output = json!({"output": {"boxes": 2}});
    for answer in [output.clone(), json!({"attempts": [output]})] {
        assert_eq!(
            unfit(&answer),
            [Unfit::StandInOfAnotherShape {
                at: pointer("/stand_ins/pack")
            }],
            "{answer}"
        );
    }
    assert_eq!(unfit(&json!({"emits": []})), []);
}

/// Each emission names a port that its node has, and holds what the port takes: a payload that is left out is held as the empty object that it is, and one on a port that the node does not have to a value's bound alone (scenario §2, §6 item 4, bounds §1).
///
/// Scenario: `pack` emits, in this order: `{"boxes": 2}` on `packed`; on `none`, which its kind does not state; `{"boxes": "two"}` on `packed`; on `packed` with no payload; on `lost`, which takes any object, with no payload; a list on `lost`; an object past a value's bound on `lost`; the same on `none`; and the payload `null` on `lost`.
///
/// Expected behavior:
/// - the second and the eighth are refused with `unknown_port` at their `port`;
/// - the third, the fourth and the last four are refused with `payload_refused` at their `payload`: for `/boxes`, a text; for `/boxes`, which is missing; for the whole, a list; twice for the whole, in the words that `machine::past_the_bound` gives of the same value; and for the whole, the null, which is not the empty object that the fifth's payload is;
/// - everything comes in the entries' order, a `port` before its `payload`, and the first and the fifth are taken.
#[test]
fn each_emission_names_a_port_of_its_node_and_holds_what_the_port_takes() {
    let large = json!({"t": "a".repeat(1_048_576)});
    let bound = past_the_bound(&large).unwrap().expected;
    let unknown = |index: usize| Unfit::UnknownPort {
        at: pointer(&format!("/stand_ins/pack/emits/{index}/port")),
    };
    assert_eq!(
        unfit(&json!({"emits": [
            {"port": "packed", "payload": {"boxes": 2}},
            {"port": "none"},
            {"port": "packed", "payload": {"boxes": "two"}},
            {"port": "packed"},
            {"port": "lost", "after_seconds": 5},
            {"port": "lost", "payload": []},
            {"port": "lost", "payload": large},
            {"port": "none", "payload": large},
            {"port": "lost", "payload": null}
        ]})),
        [
            unknown(1),
            refused(2, "/boxes", "an integer", Found::String),
            refused(3, "/boxes", "this key, which is required", Found::Missing),
            refused(5, "", "an object", Found::Array),
            refused(6, "", &bound, Found::Object),
            unknown(7),
            refused(7, "", &bound, Found::Object),
            refused(8, "", "an object", Found::Null),
        ]
    );
}

/// What is emitted on `failed` is an error, exact, whose type the kind states, with the details that it states (scenario §2, errors §1, §4).
///
/// Scenario: `pack` emits on `failed`, in this order: `shop.busy`; `shop.no_box` with its `size`; `shop.no_box` with none; `shop.busy` with details; a failure, which says `retryable`; no payload; and an error whose message is past a value's bound.
///
/// Expected behavior:
/// - the first two are taken;
/// - each other is refused with `payload_refused` at its `payload`: for `/details`, which is missing; for `/details`, which takes no value; for `/retryable`, a key that no error has; for `/message`, the first of the keys that are missing; and for the whole, past the bound.
#[test]
fn an_emission_on_failed_is_an_error_that_the_kind_states() {
    let failed = |payload: Value| json!({"port": "failed", "payload": payload});
    let large = json!({"type": "shop.busy", "message": "a".repeat(1_048_576)});
    let bound = past_the_bound(&large).unwrap().expected;
    let sized = json!({"size": "large"});
    assert_eq!(
        unfit(&json!({"emits": [
            failed(json!({"type": "shop.busy", "message": "m"})),
            failed(json!({"type": "shop.no_box", "message": "m", "details": sized})),
            failed(json!({"type": "shop.no_box", "message": "m"})),
            failed(json!({"type": "shop.busy", "message": "m", "details": sized})),
            failed(json!({"type": "shop.busy", "message": "m", "retryable": false})),
            {"port": "failed"},
            failed(large)
        ]})),
        [
            refused(2, "/details", "this key, which is required", Found::Missing),
            refused(3, "/details", "no value", Found::Object),
            refused(4, "/retryable", "no key of this name", Found::Boolean),
            refused(5, "/message", "this key, which is required", Found::Missing),
            refused(6, "", &bound, Found::Object),
        ]
    );
}

/// What is emitted on `failed` may be an error that the engine, a runner or a library makes, where an attempt at the work of a mounted process can fail with it, by the types that errors §3.1's last column speaks of: those of every kind, and `attempt.no_runner` and `closing.missing`, which are made for such a process alone; and not `connection.not_found`, since no checked kind takes a connection (scenario §2, errors §3.1, §5).
///
/// Scenario: `pack` emits on `failed` each error type that the engine makes, one after another, with the details that its type states where the published language states them of an attempt's; and `shop.closed`, which its kind does not state.
///
/// Expected behavior:
/// - ten types are taken: `attempt.lost`, `attempt.timed_out`, `attempt.no_worker`, `attempt.no_runner`, `attempt.crashed`, `closing.missing`, `result.violated`, `failure.violated`, `secret.not_found` and `given.violated`;
/// - each other is refused with `payload_refused` at its `payload`, for its `/type`.
#[test]
fn an_emission_on_failed_may_be_an_error_that_such_work_fails_with() {
    let types: Vec<String> = (EngineErrorType::ALL.into_iter())
        .map(|engine_type| engine_type.to_string())
        .chain(["shop.closed".to_owned()])
        .collect();
    let error = |error_type: &String| {
        let mut error = json!({"type": error_type, "message": "m"});
        match error_type.as_str() {
            "result.violated" | "failure.violated" | "given.violated" => {
                error["details"] = json!({"at": "/a", "expected": "text", "found": "number"});
            }
            "secret.not_found" => error["details"] = json!({"name": "key", "what": "file"}),
            _ => {}
        }
        json!({"port": "failed", "payload": error})
    };
    let emits: Vec<Value> = types.iter().map(error).collect();
    let refused: Vec<(String, String)> = (unfit(&json!({"emits": emits})).into_iter())
        .map(|unfit| {
            let Unfit::PayloadRefused { at, violation } = unfit else {
                panic!("{unfit:?}");
            };
            (at.to_string(), violation.at.to_string())
        })
        .collect();
    let taken = [
        "attempt.lost",
        "attempt.timed_out",
        "attempt.no_worker",
        "attempt.no_runner",
        "attempt.crashed",
        "closing.missing",
        "result.violated",
        "failure.violated",
        "secret.not_found",
        "given.violated",
    ];
    let expected: Vec<(String, String)> = (types.iter().enumerate())
        .filter(|(_, error_type)| !taken.contains(&error_type.as_str()))
        .map(|(index, _)| {
            let at = format!("/stand_ins/pack/emits/{index}/payload");
            (at, "/type".to_owned())
        })
        .collect();
    assert_eq!(refused, expected);
    assert_eq!(types.len() - expected.len(), taken.len());
}
