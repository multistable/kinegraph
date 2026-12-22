// SPDX-License-Identifier: Apache-2.0
//! Two keywords that judge a list or an object as a whole: `unevaluatedItems`, which gives one
//! unmet at the list, and `propertyNames`, which gives one at the object for a key.

use found::Found;
use kinegraph_validator::Unmet;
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
        expected: Some(json!(false)),
        found: Found::Array,
        of_a_key: false,
    };
    assert_eq!(unmet(&schema, &json!(["a"])), []);
    assert_eq!(unmet(&schema, &json!(["a", 1, "b"])), [one]);
}

/// `propertyNames` gives, for a key that it does not take, the keyword inside it that the key
/// does not meet, at the object, with the object's kind, as every unmet gives the kind of the
/// value at its place, and of a key; and `propertyNames: false` gives one unmet for the object,
/// whatever its keys, of a key too; while a property named `propertyNames` is a value's.
///
/// Scenario: an object whose keys are at most one character long is given a key of two, below
/// `/o`; `propertyNames: false` is given an object of two keys; and a schema whose property
/// `propertyNames` is `false` is given that property.
///
/// Expected behavior:
/// - one unmet, at `/o`, with `maxLength` at `/properties/o/propertyNames/maxLength`, `1`,
///   `Object`, and of a key;
/// - one unmet, at the object, with `false` at `/propertyNames`, `false`, `Object`, and of a
///   key;
/// - one unmet, at `/propertyNames`, with `false` at `/properties/propertyNames`, `false`,
///   `Object`, and of no key.
#[test]
fn property_names_gives_the_object_and_its_kind() {
    let schema = json!({"properties": {"o": {"propertyNames": {"maxLength": 1}}}});
    let one = Unmet {
        at: crate::at("/o"),
        keyword: "maxLength".to_owned(),
        keyword_at: crate::at("/properties/o/propertyNames/maxLength"),
        expected: Some(json!(1)),
        found: Found::Object,
        of_a_key: true,
    };
    assert_eq!(unmet(&schema, &json!({"o": {"a": 1}})), []);
    assert_eq!(unmet(&schema, &json!({"o": {"ab": 1}})), [one]);
    let none = Unmet {
        at: Pointer::root(),
        keyword: "false".to_owned(),
        keyword_at: crate::at("/propertyNames"),
        expected: Some(json!(false)),
        found: Found::Object,
        of_a_key: true,
    };
    let refused = json!({"a": 1, "b": 2});
    assert_eq!(unmet(&json!({"propertyNames": false}), &refused), [none]);
    let named = Unmet {
        at: crate::at("/propertyNames"),
        keyword: "false".to_owned(),
        keyword_at: crate::at("/properties/propertyNames"),
        expected: Some(json!(false)),
        found: Found::Object,
        of_a_key: false,
    };
    let property = json!({"properties": {"propertyNames": false}});
    assert_eq!(
        unmet(&property, &json!({"propertyNames": refused})),
        [named]
    );
}
