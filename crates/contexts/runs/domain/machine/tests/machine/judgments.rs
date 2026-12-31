// SPDX-License-Identifier: Apache-2.0
//! How a settlement is judged (machine §5.3, errors §4): a result against the schema of `main`, a failure against the failures that its kind states and the rows of the four types that a library or a provider makes.

use graphs::{EngineErrorType, ErrorType};
use runs::{Attempt, Settlement, Status};
use serde_json::{Map, Value, json};

use crate::effects::{failed_with, runs};
use crate::settlements::{Again, begun, object, refunds, settlement, taken};
use crate::{attempt_settled, step};

/// Returns the error type and the `details` of the `failure.violated` whose violation is at `at`, expects `expected` and found `found`.
fn violated(at: &str, expected: &str, found: &str) -> (ErrorType, Option<Map<String, Value>>) {
    (
        EngineErrorType::FailureViolated.error_type(),
        object(&json!({"at": at, "expected": expected, "found": found})),
    )
}

/// A settlement is judged against what the kind states: a result against the schema of `main`, and a failure against its stated failures, each with the `details` that the kind states for it, and its attempt's key is taken (types §2.5, errors §3.1, §4).
///
/// Scenario: runs of `refunding` whose node says `retry: {"attempts": 1}`, so that the first failed attempt fails the firing; attempt 1 settles with, in turn: a result with no `refund_id`; `shop.busy` with no `details`; `shop.busy` with `details`; `shop.refused` with `{"reason": "closed"}`; `shop.refused` with `{"reason": 5}`; `shop.refused` with no `details`; `shop.lost`, which the kind does not state; and `config.violated` with a violation, which the engine alone makes.
///
/// Expected behavior:
/// - the result fails `refund` with `result.violated`, at `/refund_id`, expecting "this key, which is required", with `missing` found;
/// - a failure that passes fails it with its own error: `shop.busy`, and `shop.refused` with its `details`;
/// - one that does not fails it with `failure.violated`: `shop.busy` with `details` at `/details`, expecting "no value"; `shop.refused` at `/details/reason`, expecting "text", and with no `details` at `/details`, expecting "this key, which is required"; and `shop.lost` and `config.violated` each at `/type`, expecting one of the six types that may stand there;
/// - in each, attempt 1's key is taken, no `run` is asked for, no job is open, and the run fails.
#[test]
fn a_settlement_is_judged_against_what_its_kind_states() {
    let own =
        |error_type: &str, details: &Value| (ErrorType(error_type.to_owned()), object(details));
    let types = "one of [\"shop.busy\",\"shop.refused\",\"attempt.crashed\",\"secret.not_found\",\"connection.not_found\",\"given.violated\"]";
    let cases = [
        (
            Settlement::Result(json!({"id": "r1"})),
            (
                EngineErrorType::ResultViolated.error_type(),
                object(
                    &json!({"at": "/refund_id", "expected": "this key, which is required", "found": "missing"}),
                ),
            ),
        ),
        (
            settlement("shop.busy", &Value::Null, Again::May),
            own("shop.busy", &Value::Null),
        ),
        (
            settlement("shop.busy", &json!({"why": 1}), Again::May),
            violated("/details", "no value", "object"),
        ),
        (
            settlement("shop.refused", &json!({"reason": "closed"}), Again::May),
            own("shop.refused", &json!({"reason": "closed"})),
        ),
        (
            settlement("shop.refused", &json!({"reason": 5}), Again::May),
            violated("/details/reason", "text", "number"),
        ),
        (
            settlement("shop.refused", &Value::Null, Again::May),
            violated("/details", "this key, which is required", "missing"),
        ),
        (
            settlement("shop.lost", &Value::Null, Again::May),
            violated("/type", types, "string"),
        ),
        (
            settlement(
                "config.violated",
                &json!({"at": "/cents", "expected": "an integer", "found": "string"}),
                Again::May,
            ),
            violated("/type", types, "string"),
        ),
    ];
    let graph = refunds(&json!({"retry": {"attempts": 1}}));
    let state = begun(&graph);
    for (settlement, (error_type, details)) in cases {
        let stepped = step(
            &graph,
            Some(&state),
            &attempt_settled("refund", 1, settlement),
        )
        .unwrap();
        assert_eq!(failed_with(&stepped.state, "refund"), (error_type, details));
        assert!(stepped.state.taken.contains(&taken(1)));
        assert_eq!(runs(&stepped), Vec::<&Attempt>::new());
        assert!(stepped.state.jobs.is_empty());
        assert_eq!(stepped.state.status, Status::Failed);
    }
}

/// A failure of one of the four types that a library or a provider makes passes, whatever the kind states, with the `details` that its row of errors §3.1 states, and with no others; each row is the one that its type of `runs` states, as a violation's is `runs::Violation`'s (errors §1, §4).
///
/// Scenario: runs of `refunding` whose node says `retry: {"attempts": 1}`; attempt 1 settles with, in turn: `attempt.crashed`, with no `details` and with `{"why": 1}`; `secret.not_found` with `{"name": "k", "what": "file"}`, with no `details`, with a key too many, with no `what`, and with a `what` that is none of the four words; `connection.not_found` with `{"name": "crm"}`, with a `name` that is a number, and with a secret's `what` beside its name; and `given.violated` with a violation, with one whose `at` is no pointer, and with one whose `found` is no word of a violation's.
///
/// Expected behavior:
/// - `attempt.crashed` with no `details`, the `secret.not_found` and the `connection.not_found` that their rows state, and the violation fail `refund` with their own error;
/// - each other fails it with `failure.violated`: `attempt.crashed` with `details` at `/details`, expecting "no value", since its row states none; at `/details`, expecting "this key, which is required", for a `secret.not_found` with none, since its row states them; at `/details/more`, expecting "no key of this name"; at `/details/what`, expecting "this key, which is required", and there again, for a word that is none of `runs::SecretNotFound`'s, expecting "a value that exactly one schema of \"oneOf\" takes"; at `/details/name`; at `/details/what` of a connection, expecting "no key of this name"; at `/details/at`, expecting the pattern of a pointer; and at `/details/found`, for a word that is none of `runs::Violation`'s, expecting the same;
/// - in each, attempt 1's key is taken.
#[test]
fn a_library_type_s_failure_is_validated_against_its_row() {
    let violation = json!({"at": "/cents", "expected": "\"minimum\": 1", "found": "number"});
    let own =
        |error_type: &str, details: &Value| (ErrorType(error_type.to_owned()), object(details));
    let kept = [
        ("attempt.crashed", Value::Null),
        ("secret.not_found", json!({"name": "k", "what": "file"})),
        ("connection.not_found", json!({"name": "crm"})),
        ("given.violated", violation),
    ];
    let kept =
        kept.map(|(error_type, details)| (error_type, details.clone(), own(error_type, &details)));
    let one_of = "a value that exactly one schema of \"oneOf\" takes";
    let pointer = "text in which the pattern \"^(/([^~/]|~[01])*)*$\" is found";
    let required = "this key, which is required";
    let refused = [
        (
            "attempt.crashed",
            json!({"why": 1}),
            violated("/details", "no value", "object"),
        ),
        (
            "secret.not_found",
            Value::Null,
            violated("/details", required, "missing"),
        ),
        (
            "secret.not_found",
            json!({"name": "k", "what": "file", "more": 1}),
            violated("/details/more", "no key of this name", "number"),
        ),
        (
            "secret.not_found",
            json!({"name": "k"}),
            violated("/details/what", required, "missing"),
        ),
        (
            "secret.not_found",
            json!({"name": "k", "what": "vault"}),
            violated("/details/what", one_of, "string"),
        ),
        (
            "connection.not_found",
            json!({"name": 5}),
            violated("/details/name", "text", "number"),
        ),
        (
            "connection.not_found",
            json!({"name": "crm", "what": "file"}),
            violated("/details/what", "no key of this name", "string"),
        ),
        (
            "given.violated",
            json!({"at": "cents", "expected": "1", "found": "number"}),
            violated("/details/at", pointer, "string"),
        ),
        (
            "given.violated",
            json!({"at": "/cents", "expected": "1", "found": "nothing"}),
            violated("/details/found", one_of, "string"),
        ),
    ];
    let graph = refunds(&json!({"retry": {"attempts": 1}}));
    let state = begun(&graph);
    for (error_type, details, judged) in kept.into_iter().chain(refused) {
        let stepped = step(
            &graph,
            Some(&state),
            &attempt_settled("refund", 1, settlement(error_type, &details, Again::May)),
        )
        .unwrap();
        assert_eq!(
            failed_with(&stepped.state, "refund"),
            judged,
            "{error_type} {details}"
        );
        assert!(
            stepped.state.taken.contains(&taken(1)),
            "{error_type} {details}"
        );
    }
}

/// The `details` of an error of an attempt that no library makes are held to those that errors §3.1 states for its type, as a library's are: a violation where it states one, and none where it states none (errors §1, §3.1).
///
/// Scenario: `refund`'s effect is asked for the violation of the details of `result.violated` with a violation; of `failure.violated` with no `details`; and of `attempt.timed_out` with `{"why": 1}`.
///
/// Expected behavior:
/// - `result.violated` with a violation has none;
/// - `failure.violated` with no `details` has one at `/details`, expecting "this key, which is required", with `missing` found;
/// - `attempt.timed_out` with `{"why": 1}` has one at `/details`, expecting "no value", with `object` found.
#[test]
fn an_attempt_error_s_details_are_held_to_those_that_errors_3_1_states_for_its_type() {
    let graph = refunds(&json!({}));
    let Some(check::Shape::Effect(effect)) = graph
        .node(&graphs::Name("refund".to_owned()))
        .map(check::Node::shape)
    else {
        panic!("`refunds` holds the effect `refund`");
    };
    let violation_of = |error: Value| {
        let error: runs::Error = serde_json::from_value(error).unwrap();
        kinegraph_machine::details_violated(effect.manifested(), &error)
            .map(|violation| serde_json::to_value(violation).unwrap())
    };
    assert_eq!(
        violation_of(json!({
            "type": "result.violated",
            "message": "m",
            "details": {"at": "/refund_id", "expected": "text", "found": "number"}
        })),
        None
    );
    assert_eq!(
        violation_of(json!({"type": "failure.violated", "message": "m"})),
        Some(
            json!({"at": "/details", "expected": "this key, which is required", "found": "missing"})
        )
    );
    assert_eq!(
        violation_of(json!({"type": "attempt.timed_out", "message": "m", "details": {"why": 1}})),
        Some(json!({"at": "/details", "expected": "no value", "found": "object"}))
    );
}
