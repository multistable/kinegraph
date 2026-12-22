// SPDX-License-Identifier: Apache-2.0
//! The validator of one subschema, read within the whole schema that holds it.

use found::Found;
use kinegraph_validator::{Unmet, Validator};
use serde_json::{Value, json};

use crate::at;

/// Returns what `value` does not meet of the subschema of `schema` at `position`.
fn unmet_at(schema: &Value, position: &str, value: &Value) -> Vec<Unmet> {
    let whole = Validator::new(schema).unwrap();
    whole.at(&at(position)).unwrap().unmet(value)
}

/// A subschema is judged by its own keywords alone, and its unmet keywords point into the
/// whole schema.
///
/// Scenario: an object that requires `a` and `b`, and whose `a` holds a minimum, is read
/// whole; the validator of `a`'s schema is given a number below the minimum, and one above.
///
/// Expected behavior:
/// - the number below gives one unmet, the minimum, at the value's root, with the keyword's
///   place in the whole schema and its value;
/// - the number above passes: neither `required` nor anything beside `a`'s schema judges it.
#[test]
fn a_subschema_is_judged_by_its_own_keywords_alone() {
    let schema =
        json!({"required": ["a", "b"], "properties": {"a": {"minimum": 1}}, "maxProperties": 0});
    let below = Unmet {
        at: at(""),
        keyword: "minimum".to_owned(),
        keyword_at: at("/properties/a/minimum"),
        expected: Some(json!(1)),
        found: Found::Number,
        of_a_key: false,
    };
    assert_eq!(unmet_at(&schema, "/properties/a", &json!(0)), [below]);
    assert_eq!(unmet_at(&schema, "/properties/a", &json!(2)), []);
}

/// A reference in a subschema resolves as it does in the whole schema, in either draft and
/// whether the root states an `$id` or not.
///
/// Scenario: a subschema that refers to a definition of the whole, in a 2020-12 schema with no
/// `$id`, one with an absolute `$id`, one with a relative `$id`, and a Draft 7 schema that
/// refers into `definitions`; each is given text where the definition takes an integer.
///
/// Expected behavior:
/// - each gives one unmet, `type`, at the definition's place in the whole schema.
#[test]
fn a_reference_in_a_subschema_resolves_as_in_the_whole() {
    let rows = [
        (
            json!({"properties": {"a": {"$ref": "#/$defs/n"}}, "$defs": {"n": {"type": "integer"}}}),
            "/$defs/n/type",
        ),
        (
            json!({"$id": "https://example.com/root.json", "properties": {"a": {"$ref": "#/$defs/n"}}, "$defs": {"n": {"type": "integer"}}}),
            "/$defs/n/type",
        ),
        (
            json!({"$id": "root.json", "properties": {"a": {"$ref": "#/$defs/n"}}, "$defs": {"n": {"type": "integer"}}}),
            "/$defs/n/type",
        ),
        (
            json!({"$schema": "http://json-schema.org/draft-07/schema#", "properties": {"a": {"$ref": "#/definitions/n"}}, "definitions": {"n": {"type": "integer"}}}),
            "/definitions/n/type",
        ),
    ];
    for (schema, place) in rows {
        let unmet = unmet_at(&schema, "/properties/a", &json!("1"));
        let places: Vec<_> = unmet
            .iter()
            .map(|unmet| (unmet.keyword.as_str(), unmet.keyword_at.as_str()))
            .collect();
        assert_eq!(places, [("type", place)], "{schema}");
    }
}

/// A subschema is found by its pointer however its keys are written.
///
/// Scenario: a property named with a space, a percent sign, a slash and a tilde holds a
/// maximum; its validator is given a number past it.
///
/// Expected behavior:
/// - one unmet, the maximum, at the property's place in the whole schema.
#[test]
fn a_subschema_is_found_whatever_its_key_holds() {
    let schema = json!({"properties": {"a b%/~": {"maximum": 1}}});
    let unmet = unmet_at(&schema, "/properties/a b%~1~0", &json!(2));
    assert_eq!(unmet.len(), 1);
    assert_eq!(unmet[0].keyword_at, at("/properties/a b%~1~0/maximum"));
}

/// A pointer that leads to no subschema gives no validator.
///
/// Scenario: a schema is asked for the validator at a place that it does not hold, at the
/// value of `properties`, at the value of `required`, at a keyword's number, and at an object
/// inside `const`.
///
/// Expected behavior:
/// - each gives none; the root gives the whole.
#[test]
fn a_pointer_to_no_subschema_gives_no_validator() {
    let schema =
        json!({"required": ["a"], "properties": {"a": {"minimum": 1}}, "const": {"b": {}}});
    let whole = Validator::new(&schema).unwrap();
    for place in [
        "/nothing",
        "/properties",
        "/required",
        "/properties/a/minimum",
        "/const/b",
    ] {
        assert!(whole.at(&at(place)).is_none(), "{place}");
    }
    let root = whole.at(&at("")).unwrap();
    assert_eq!(root.unmet(&json!({})).len(), 2);
}
