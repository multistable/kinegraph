// SPDX-License-Identifier: Apache-2.0
//! Each operator of a predicate, told by its answers, against document §4: a document writes the operator's name in a switch's case, and the port that the machine makes active says whether the predicate held.

use graphs::Name;
use runs::{Reached, State};
use serde_json::{Value, json};

use super::switched;
use crate::reached;

/// Returns the input of each run, after the name that the table gives it: `a`, the subject of every test of the table, is missing from the first and holds a value of its own in each other.
fn inputs() -> [(&'static str, Value); 18] {
    [
        ("missing", json!({})),
        ("null", json!({"a": null})),
        ("false", json!({"a": false})),
        ("true", json!({"a": true})),
        ("0", json!({"a": 0})),
        ("2", json!({"a": 2})),
        ("3", json!({"a": 3})),
        ("4", json!({"a": 4})),
        ("empty text", json!({"a": ""})),
        ("ab", json!({"a": "ab"})),
        ("abc", json!({"a": "abc"})),
        ("cab", json!({"a": "cab"})),
        ("cabc", json!({"a": "cabc"})),
        ("axb", json!({"a": "axb"})),
        ("empty list", json!({"a": []})),
        ("list of ab", json!({"a": ["ab"]})),
        ("empty object", json!({"a": {}})),
        ("object with ab", json!({"a": {"ab": 1}})),
    ]
}

/// Returns the names of the inputs but `those`, in their order.
fn all_but(those: &[&str]) -> Vec<&'static str> {
    (inputs().into_iter())
        .map(|(name, _)| name)
        .filter(|name| !those.contains(name))
        .collect()
}

/// Returns the table, a row for each operator, in the order of document §4: its predicate, as a document writes it, and the inputs of which the page says that it holds, in the order of [`inputs`]. The operators that take a value of one form are given one value, so that one in the place of another gives the other's answers.
fn table() -> Value {
    let at_least_3 = json!({"op": "greater_than_or_equal", "subject": "input.a", "value": 3});
    let at_most_3 = json!({"op": "less_than_or_equal", "subject": "input.a", "value": 3});
    let above_3 = json!({"op": "greater_than", "subject": "input.a", "value": 3});
    let with_ab = ["ab", "abc", "cab", "cabc", "list of ab", "object with ab"];
    let falsy = [
        "missing",
        "null",
        "false",
        "0",
        "empty text",
        "empty list",
        "empty object",
    ];
    json!([
        [{"op": "and", "conditions": [at_least_3, at_most_3]}, ["3"]],
        [{"op": "or", "conditions": [at_least_3, at_most_3]}, ["0", "2", "3", "4"]],
        [{"op": "not", "condition": above_3}, all_but(&["4"])],
        [{"op": "equals", "subject": "input.a", "value": "ab"}, ["ab"]],
        [{"op": "not_equals", "subject": "input.a", "value": "ab"}, all_but(&["ab"])],
        [above_3, ["4"]],
        [at_least_3, ["3", "4"]],
        [{"op": "less_than", "subject": "input.a", "value": 3}, ["0", "2"]],
        [at_most_3, ["0", "2", "3"]],
        [{"op": "in", "subject": "input.a", "value": [4, "abc"]}, ["4", "abc"]],
        [{"op": "not_in", "subject": "input.a", "value": [4, "abc"]}, all_but(&["4", "abc"])],
        [{"op": "contains", "subject": "input.a", "value": "ab"}, with_ab],
        [{"op": "not_contains", "subject": "input.a", "value": "ab"}, all_but(&with_ab)],
        [{"op": "starts_with", "subject": "input.a", "value": "ab"}, ["ab", "abc"]],
        [{"op": "ends_with", "subject": "input.a", "value": "ab"}, ["ab", "cab"]],
        [{"op": "matches", "subject": "input.a", "value": "a.b"}, ["axb"]],
        [{"op": "exists", "subject": "input.a"}, all_but(&["missing"])],
        [{"op": "not_exists", "subject": "input.a"}, ["missing"]],
        [{"op": "is_null", "subject": "input.a"}, ["null"]],
        [{"op": "is_not_null", "subject": "input.a"}, all_but(&["missing", "null"])],
        [{"op": "is_truthy", "subject": "input.a"}, all_but(&falsy)],
        [{"op": "is_falsy", "subject": "input.a"}, falsy]
    ])
}

/// Returns whether the switch `c` made `port` active in the run of `state`.
fn is_active(state: &State, port: &str) -> bool {
    let Reached::Succeeded { ports } = reached(state, "c") else {
        panic!("the switch succeeds");
    };
    ports.contains(&Name(port.to_owned()))
}

/// The operator that a document names is the one that its run asks: each holds of the inputs of which document §4 says so and of no other, and no two answer alike.
///
/// Scenario: a switch under `all_matches` has a case for each row of the table of the 22 operators, whose guard is the row's predicate and whose port has the operator's name, with a transform after each port; a run of it starts with each of the inputs.
///
/// Expected behavior:
/// - the port of each operator is active in the runs of the inputs that its row names, and in no other;
/// - no two rows name the same inputs.
#[test]
fn each_operator_that_a_document_names_gives_its_own_answers() {
    let table = table();
    let rows = table.as_array().unwrap();
    let operators: Vec<&str> = (rows.iter())
        .map(|row| row[0]["op"].as_str().unwrap())
        .collect();
    let cases: Vec<Value> = (rows.iter().zip(&operators))
        .map(|(row, port)| json!({"port": port, "when": row[0]}))
        .collect();
    let with = json!({"cases": cases, "mode": "all_matches"});
    let ran = inputs().map(|(name, input)| (name, switched(&with, &operators, input)));
    for (index, (row, operator)) in rows.iter().zip(&operators).enumerate() {
        let held: Vec<&str> = (ran.iter())
            .filter(|(_, state)| is_active(state, operator))
            .map(|(name, _)| *name)
            .collect();
        assert_eq!(json!(held), row[1], "{operator}");
        for (other, named) in rows[..index].iter().zip(&operators) {
            assert_ne!(row[1], other[1], "{operator} and {named}");
        }
    }
}
