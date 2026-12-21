// SPDX-License-Identifier: Apache-2.0
//! Two keywords that judge a list or an object as a whole: `unevaluatedItems`, which gives one
//! unmet at the list, and `propertyNames`, which gives one at the object for a key.

use kinegraph_validator::{Found, Unmet};
use pointer::Pointer;
use serde_json::json;

use crate::unmet;

/// `unevaluatedItems` gives one unmet at the list, however many of its items it does not take.
///
/// Scenario: a list whose first item is text, and which takes no other item, is given text and
/// then two more items.
///
/// Expected behavior:
/// - one unmet, at the list, with `false` and `Array`.
#[test]
fn unevaluated_items_gives_one_unmet_at_the_list() {
    let schema = json!({"prefixItems": [{"type": "string"}], "unevaluatedItems": false});
    let one = Unmet {
        at: Pointer::root(),
        keyword: "unevaluatedItems".to_owned(),
        keyword_at: crate::at("/unevaluatedItems"),
        expected: json!(false),
        found: Found::Array,
    };
    assert_eq!(unmet(&schema, &json!(["a"])), []);
    assert_eq!(unmet(&schema, &json!(["a", 1, "b"])), [one]);
}

/// `propertyNames` gives, for a key that it does not take, the keyword inside it that the key
/// does not meet, at the object, with the key's kind, which is text.
///
/// Scenario: an object whose keys are at most one character long is given a key of two, below
/// `/o`.
///
/// Expected behavior:
/// - one unmet, at `/o`, with `maxLength` at `/properties/o/propertyNames/maxLength`, `1`, and
///   `String`.
#[test]
fn property_names_gives_the_object_and_the_key_s_kind() {
    let schema = json!({"properties": {"o": {"propertyNames": {"maxLength": 1}}}});
    let one = Unmet {
        at: crate::at("/o"),
        keyword: "maxLength".to_owned(),
        keyword_at: crate::at("/properties/o/propertyNames/maxLength"),
        expected: json!(1),
        found: Found::String,
    };
    assert_eq!(unmet(&schema, &json!({"o": {"a": 1}})), []);
    assert_eq!(unmet(&schema, &json!({"o": {"ab": 1}})), [one]);
}
