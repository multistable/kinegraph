// SPDX-License-Identifier: Apache-2.0
//! The value of each operator of a predicate: each form that its page gives it, which the document's schema must take, and each other form, which it must refuse, an expression among them, which no operator takes (document §4).

use serde_json::{Value, json};

use super::documents::document;
use super::{passed, refused};
use crate::schemas::File;

/// A value of each form, each with its name: a literal of each kind, and an expression standing alone or inside a literal at each depth.
fn forms() -> [(&'static str, Value); 13] {
    [
        ("null", json!(null)),
        ("a boolean", json!(true)),
        ("a number", json!(1.5)),
        ("a text", json!("a")),
        ("a long text", json!("a".repeat(8193))),
        ("an object", json!({"a": 1})),
        ("a list", json!([1, "a", null])),
        ("a nested object and list", json!({"a": [1, {"b": null}]})),
        ("an expression", json!({"$expr": "input.b"})),
        (
            "an expression that names its language",
            json!({"$expr": "input.b", "lang": "jsonata"}),
        ),
        (
            "a list that holds an expression",
            json!([{"$expr": "input.b"}]),
        ),
        (
            "an object that holds an expression",
            json!({"k": {"$expr": "input.b"}}),
        ),
        (
            "an expression in a list in an object",
            json!({"k": [{"$expr": "input.b"}]}),
        ),
    ]
}

/// The operators that take a value, each with the names of the forms of value that its page gives it.
const TAKES: [(&str, &[&str]); 13] = [
    ("equals", &ANY),
    ("not_equals", &ANY),
    ("contains", &ANY),
    ("not_contains", &ANY),
    ("greater_than", &ORDER),
    ("greater_than_or_equal", &ORDER),
    ("less_than", &ORDER),
    ("less_than_or_equal", &ORDER),
    ("in", &["a list"]),
    ("not_in", &["a list"]),
    ("starts_with", &TEXT),
    ("ends_with", &TEXT),
    ("matches", &["a text"]),
];

/// Every form of a literal at a position that takes no expression. An expression is none, and no object in one holds the key `$expr` at any depth.
const ANY: [&str; 8] = [
    "null",
    "a boolean",
    "a number",
    "a text",
    "a long text",
    "an object",
    "a list",
    "a nested object and list",
];

/// A number or a text, which the four comparisons order against.
const ORDER: [&str; 3] = ["a number", "a text", "a long text"];

/// A text of any length, which `starts_with` and `ends_with` look for.
const TEXT: [&str; 2] = ["a text", "a long text"];

/// Guards, each with its name.
type Guards = Vec<(String, Value)>;

/// Returns, for each operator that takes a value, a guard with a value of each form, split into the forms that its page gives it and the others.
fn guards() -> (Guards, Guards) {
    let (mut given, mut other) = (Vec::new(), Vec::new());
    for (op, takes) in TAKES {
        for (form, value) in forms() {
            let guard = json!({"op": op, "subject": "input.a", "value": value});
            let case = (format!("`{op}` with {form}"), guard);
            if takes.contains(&form) {
                given.push(case);
            } else {
                other.push(case);
            }
        }
    }
    (given, other)
}

/// Returns the cases that plant each guard as a node's guard.
fn cases(guards: &[(String, Value)]) -> Vec<(&str, &str, &str, Value)> {
    guards
        .iter()
        .map(|(label, guard)| (label.as_str(), "/nodes/1", "when", guard.clone()))
        .collect()
}

/// A document's schema takes the value of each operator in each form that its page gives it.
///
/// Scenario: a document that passes is given, one at a time, as its node's guard, each operator that takes a value with a value of each form its page gives it: any literal for `equals`, `not_equals`, `contains` and `not_contains`, a nested object and list among them; a number or a text for the four comparisons; a list for `in` and `not_in`; a text for `starts_with`, `ends_with` and `matches`, of any length but for `matches`.
///
/// Expected behavior:
/// - every one of the documents passes.
#[test]
fn each_operator_takes_a_value_of_each_form_its_page_gives() {
    let (given, _) = guards();

    assert_eq!(
        refused(File::Document, &document(), &cases(&given)),
        Ok(Vec::new())
    );
}

/// A document's schema refuses the value of each operator in each form that its page does not give it.
///
/// Scenario: a document that passes is given, one at a time, as its node's guard, each operator that takes a value with a value of each other form: a boolean, null, an object or a list for a comparison; anything but a list for `in` and `not_in`; anything but a text for `starts_with`, `ends_with` and `matches`, and a text past 8,192 characters for `matches`; and for every operator an expression, alone, with `lang` beside its text, or inside a list, an object, or a list in an object, which is no literal.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn each_operator_refuses_a_value_of_each_form_its_page_does_not_give() {
    let (_, other) = guards();

    assert_eq!(
        passed(File::Document, &document(), &cases(&other)),
        Ok(Vec::new())
    );
}

/// A document's schema takes a list of literals of every form as the value of `in` and of `not_in`.
///
/// Scenario: a document that passes is given, as its node's guard, `in` and then `not_in` with a list that holds a boolean, null, a number, a text, an object, a list, and an object and a list that nest the others.
///
/// Expected behavior:
/// - both documents pass.
#[test]
fn a_list_of_literals_of_every_form_passes_in_in_and_not_in() {
    let literals =
        json!([true, null, 1.5, "a", {"a": 1}, [1], {"a": [1, {"b": null}]}, [[1, {"b": [null]}]]]);
    let guards: Vec<(String, Value)> = ["in", "not_in"]
        .into_iter()
        .map(|op| {
            (
                format!("`{op}` with a list of every form"),
                json!({"op": op, "subject": "input.a", "value": literals}),
            )
        })
        .collect();

    assert_eq!(
        refused(File::Document, &document(), &cases(&guards)),
        Ok(Vec::new())
    );
}

/// A document's schema refuses an expression at each depth of the list of `in` and of `not_in`, since each item is a literal.
///
/// Scenario: a document that passes is given, one at a time, as its node's guard, `in` and then `not_in` with a list that holds an expression: as an item, inside an item that is a list, inside an item that is an object, and inside a list inside such an object.
///
/// Expected behavior:
/// - each of the documents is refused.
#[test]
fn in_and_not_in_refuse_an_expression_at_each_depth_of_their_list() {
    let expression = json!({"$expr": "input.b"});
    let lists = [
        ("as an item", json!([expression])),
        ("inside a list", json!([[expression]])),
        ("inside an object", json!([{"k": expression}])),
        ("inside a list in an object", json!([{"k": [expression]}])),
    ];
    let guards: Vec<(String, Value)> = ["in", "not_in"]
        .into_iter()
        .flat_map(|op| {
            lists.iter().map(move |(depth, list)| {
                (
                    format!("`{op}` with an expression {depth}"),
                    json!({"op": op, "subject": "input.a", "value": list}),
                )
            })
        })
        .collect();

    assert_eq!(
        passed(File::Document, &document(), &cases(&guards)),
        Ok(Vec::new())
    );
}
