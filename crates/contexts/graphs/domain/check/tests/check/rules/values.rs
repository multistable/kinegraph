// SPDX-License-Identifier: Apache-2.0
//! Where one sentence says that a value is not of its form or is outside its bounds, the value chooses the finding's rule: `wrong_form` where it is not of the form that its place takes, `out_of_bounds` where it is of that form and outside the bounds that its page states.

use graphs::Rule;
use kinegraph_check::{check, parse};
use serde_json::{Value, json};

use crate::lock::projects::{effect, lock_file};

/// Returns the rule of each finding that the check makes of `document`, beside the lock file of the effect `shop.refund@1`, at `at`.
fn ruled(document: &Value, at: &str) -> Vec<Rule> {
    let parsed = parse(&document.to_string(), None).unwrap();
    let manifests = [effect("shop.refund", "1", "Refund an order.")];
    let found = check(&parsed, &lock_file(&manifests)).unwrap_err();
    (found.into_iter())
        .filter(|finding| finding.at.as_str() == at)
        .map(|finding| finding.rule)
        .collect()
}

/// Returns a document whose trigger leads to `node`, with `when` on the edge, where it is given.
fn leading_to(node: &Value, when: Option<&Value>) -> Value {
    let mut edge = json!({"from": "start", "to": node["id"]});
    if let Some(when) = when {
        edge["when"] = when.clone();
    }
    json!({
        "kinegraph": 1,
        "name": "example",
        "nodes": [{"id": "start", "kind": "on_start@1"}, node],
        "edges": [edge],
    })
}

/// Returns a node of the effect `shop.refund@1` that states `field` as `value`, and `retry` as `retry`, where each is given.
fn refund(field: Option<(&str, Value)>, retry: Option<Value>) -> Value {
    let mut node = json!({"id": "refund", "kind": "shop.refund@1"});
    if let Some((field, value)) = field {
        node[field] = value;
    }
    if let Some(retry) = retry {
        node["retry"] = retry;
    }
    node
}

/// A label, a retry's field, a node's `timeout_seconds`, a wait's length and the conditions of `and` are refused as of another form where they are, and as outside their bounds where they are of their form.
///
/// Scenario: each is given a value of another form, and then a value of its form outside its bounds: a label as a number and as text of 121 characters; `attempts` and `hold_seconds` as 1.5 and as 0; `first_seconds` as text and as -1; `factor` as text and as 0.5; `timeout_seconds` as 0.5 and as 0; a wait's `duration_seconds` as 1.5 and as 0; and the conditions of `and` as an object and as a list of one predicate.
///
/// Expected behavior:
/// - each value of another form has one finding at it, `wrong_form`;
/// - each value of its form outside its bounds has one finding at it, `out_of_bounds`.
#[test]
fn a_value_of_another_form_and_one_outside_its_bounds_have_each_its_rule() {
    let long = "a".repeat(121);
    let label = |value: Value| leading_to(&refund(Some(("label", value)), None), None);
    let retry = |field: &str, value: Value| {
        let retry = json!({ field: value });
        leading_to(&refund(None, Some(retry)), None)
    };
    let timeout = |value: Value| leading_to(&refund(Some(("timeout_seconds", value)), None), None);
    let wait = |value: Value| {
        let hold = json!({"id": "hold", "kind": "wait@1", "with": {"duration_seconds": value}});
        leading_to(&hold, None)
    };
    let and = |conditions: Value| {
        let when = json!({"op": "and", "conditions": conditions});
        leading_to(&refund(None, None), Some(&when))
    };
    let equals = json!({"op": "equals", "subject": "input.a", "value": 1});
    let cases = [
        (
            label(json!(5)),
            "/nodes/1/label",
            label(json!(long)),
            "/nodes/1/label",
        ),
        (
            retry("attempts", json!(1.5)),
            "/nodes/1/retry/attempts",
            retry("attempts", json!(0)),
            "/nodes/1/retry/attempts",
        ),
        (
            retry("hold_seconds", json!(1.5)),
            "/nodes/1/retry/hold_seconds",
            retry("hold_seconds", json!(0)),
            "/nodes/1/retry/hold_seconds",
        ),
        (
            retry("first_seconds", json!("soon")),
            "/nodes/1/retry/first_seconds",
            retry("first_seconds", json!(-1)),
            "/nodes/1/retry/first_seconds",
        ),
        (
            retry("factor", json!("twice")),
            "/nodes/1/retry/factor",
            retry("factor", json!(0.5)),
            "/nodes/1/retry/factor",
        ),
        (
            timeout(json!(0.5)),
            "/nodes/1/timeout_seconds",
            timeout(json!(0)),
            "/nodes/1/timeout_seconds",
        ),
        (
            wait(json!(1.5)),
            "/nodes/1/with/duration_seconds",
            wait(json!(0)),
            "/nodes/1/with/duration_seconds",
        ),
        (
            and(json!({})),
            "/edges/0/when/conditions",
            and(json!([equals])),
            "/edges/0/when/conditions",
        ),
    ];

    for (unformed, at, outside, outside_at) in cases {
        assert_eq!(ruled(&unformed, at), [Rule::WrongForm], "{unformed}");
        assert_eq!(
            ruled(&outside, outside_at),
            [Rule::OutOfBounds],
            "{outside}"
        );
    }
}

/// A wait's length that is a literal path from a source is refused as a path written as text, not as a value of another form.
///
/// Scenario: a wait's `duration_seconds` is the text `$.input.seconds`.
///
/// Expected behavior:
/// - it has one finding at it, `path_as_text`.
#[test]
fn a_wait_s_length_written_as_a_path_in_text_is_a_path_as_text() {
    let hold =
        json!({"id": "hold", "kind": "wait@1", "with": {"duration_seconds": "$.input.seconds"}});

    let ruled = ruled(&leading_to(&hold, None), "/nodes/1/with/duration_seconds");

    assert_eq!(ruled, [Rule::PathAsText]);
}
