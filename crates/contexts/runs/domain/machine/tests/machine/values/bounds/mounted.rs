// SPDX-License-Identifier: Apache-2.0
//! What the work of a mounted process emits, against a value's bound (bounds §1, types §2.5): a payload on a port that its kind states, and an error on `failed`.

use graphs::EngineErrorType;
use runs::Violation;
use serde_json::{Value, json};

use super::{DEEPER, LARGER, bytes, nested, past, text};
use crate::{document, emitted, graph_beside, reached, started, step, succeeded};

/// Returns the manifest of the mounted process `shop.hold`: its port `held` takes any value, and it states `shop.refused`, whose `details` are any object.
fn hold() -> Value {
    json!({
        "manifest": 1,
        "kind": "shop.hold",
        "version": "1",
        "shape": "process",
        "description": "Hold an order.",
        "config": {"type": "object", "additionalProperties": false},
        "ports": {"held": {"closes": true, "schema": {}}},
        "failures": {
            "shop.refused": {"description": "The desk refused the order.", "details": {"type": "object"}}
        },
        "runner": "temporal",
        "timeout_seconds": 60
    })
}

/// An emission whose payload is past the bound closes its firing on `failed` with `emission.violated`, though the schema of its port would pass it; and so does an error on `failed`, though what its kind states of its error type would pass it (bounds §1, types §2.5, errors §4).
///
/// Scenario: a run of a start and `hold`, of `shop.hold@1`, whose work emits on `held` a text of 1,048,576 bytes, then one of 1,048,577, an object 128 deep, then one 129 deep; and on `failed` a `shop.refused` whose `details` hold a text `t` that makes the error 1,048,576 bytes, then 1,048,577, and one whose `details` hold an object `v` 126 deep, then 127 deep, so that the error nests 128 deep, then 129.
///
/// Expected behavior:
/// - the text at the bound, and the object 128 deep, close `hold` on `held`, and the errors at the bound close it on `failed`, each with its payload as it stands;
/// - the larger text closes it on `failed` with `emission.violated`, whose `details` are the violation of a string larger than the bound, and the deeper object with that of an object that nests deeper;
/// - the larger error closes it on `failed` with `emission.violated` too, and the violation of an object larger than the bound, and the deeper with that of an object that nests deeper, each of the error whole.
#[test]
fn an_emission_past_the_bound_closes_its_firing_on_failed_with_emission_violated() {
    let written = document(
        &json!([{"id": "start", "kind": "on_start@1"}, {"id": "hold", "kind": "shop.hold@1"}]),
        &json!([{"from": "start", "to": "hold"}]),
        None,
    );
    let graph = graph_beside(&written, &[hold()]);
    let begun = step(&graph, None, &started("start", json!({})))
        .unwrap()
        .state;
    let closing = |port: &str, payload: &Value| {
        let emission = emitted("hold", "e-1", port, payload.clone());
        let state = step(&graph, Some(&begun), &emission).unwrap().state;
        let token = state.tokens.last().unwrap().clone();
        assert_eq!(reached(&state, "hold"), &succeeded(&[&token.port.0]));
        (token.port.0, token.payload)
    };
    // Neither gives back a payload of a million bytes, which the message of a red test would hold.
    let stands = |port: &str, payload: Value| closing(port, &payload) == (port.to_owned(), payload);
    let judged = |port: &str, payload: &Value| {
        let (on, error) = closing(port, payload);
        let violation = serde_json::from_value::<Violation>(error["details"].clone());
        (on, error["type"].clone(), violation.ok())
    };
    let violated = |expected, found| {
        (
            "failed".to_owned(),
            Value::String(EngineErrorType::EmissionViolated.error_type().0),
            Some(past(expected, found)),
        )
    };

    assert!(stands("held", text(1_048_574)));
    assert!(stands("held", nested(128)));
    assert_eq!(judged("held", &text(1_048_575)), violated(LARGER, "string"));
    assert_eq!(judged("held", &nested(129)), violated(DEEPER, "object"));

    let refused = |details: Value| json!({"type": "shop.refused", "message": "It was refused.", "details": details});
    let letters = 1_048_576 - bytes(&refused(json!({"t": ""})));
    let at_the_bound = refused(json!({"t": text(letters)}));
    assert_eq!(bytes(&at_the_bound), 1_048_576);
    assert!(stands("failed", at_the_bound));
    assert!(stands("failed", refused(json!({"v": nested(126)}))));
    assert_eq!(
        judged("failed", &refused(json!({"t": text(letters + 1)}))),
        violated(LARGER, "object")
    );
    assert_eq!(
        judged("failed", &refused(json!({"v": nested(127)}))),
        violated(DEEPER, "object")
    );
}
