// SPDX-License-Identifier: Apache-2.0
//! A value of JSON made a literal, where it holds no expression (document §4).

use kinegraph_graphs::{Literal, Object};
use serde_json::json;

use crate::values::written;

/// A value of JSON of each kind is made the literal that writes it again.
///
/// Scenario: a value that holds null, a boolean, a whole number and one with a fraction, text, a list and an object inside an object is made a literal.
///
/// Expected behavior:
/// - it is the literal of each part, case by case;
/// - it writes the value again as JSON.
#[test]
fn a_value_of_each_kind_is_made_the_literal_that_writes_it() {
    let value = json!({"a": [null, true, 1, 1.5, "t", {"b": []}]});
    let literal = Literal::of(&value);
    let inner = Literal::Object(Object([("b".to_owned(), Literal::List(Vec::new()))].into()));
    let list = Literal::List(vec![
        Literal::Null,
        Literal::Boolean(true),
        Literal::Number(1.into()),
        Literal::Number(serde_json::Number::from_f64(1.5).unwrap()),
        Literal::Text("t".to_owned()),
        inner,
    ]);
    let expected = Literal::Object(Object([("a".to_owned(), list)].into()));
    assert_eq!(literal, Some(expected));
    assert_eq!(literal.map(|literal| written(&literal)), Some(value));
}

/// A value that holds an object with the key `$expr`, at any depth, is no literal, since a document reads such an object as an expression or refuses it.
///
/// Scenario: an expression, an object that holds `$expr` beside another key, and an expression in a list inside an object are each made a literal; and an object whose `$expr` is a value, not a key, is too.
///
/// Expected behavior:
/// - the first three give none;
/// - the last gives its literal.
#[test]
fn a_value_that_holds_the_key_expr_at_any_depth_is_no_literal() {
    let refused = [
        json!({"$expr": "x"}),
        json!({"$expr": "x", "a": 1}),
        json!({"a": [1, {"$expr": "x"}]}),
    ];
    let made: Vec<Option<Literal>> = refused.iter().map(Literal::of).collect();
    assert_eq!(made, [None, None, None]);
    let text = Literal::Text("$expr".to_owned());
    let kept = Literal::Object(Object([("a".to_owned(), text)].into()));
    assert_eq!(Literal::of(&json!({"a": "$expr"})), Some(kept));
}
