// SPDX-License-Identifier: Apache-2.0
//! A key that is not there: missing at the key that is required, and never null.

use found::Found;
use kinegraph_validator::Unmet;
use pointer::Pointer;
use serde_json::json;

use crate::unmet;

/// A required key that is not there is missing, at the key itself, once for each such key.
///
/// Scenario: an object that requires `a` and `b` is given `b` alone; an object inside one is
/// given no key that it requires; and an object that requires `a/b` is given nothing.
///
/// Expected behavior:
/// - each required key that is not there gives one `required` unmet, at the pointer to the key,
///   with the list that names it and `Missing` as what was found.
#[test]
fn a_required_key_that_is_not_there_is_missing_at_the_key() {
    let missing = |at: &str, keyword_at: &str, expected| Unmet {
        at: crate::at(at),
        keyword: "required".to_owned(),
        keyword_at: crate::at(keyword_at),
        expected: Some(expected),
        found: Found::Missing,
        of_a_key: false,
    };
    let two = json!({"required": ["a", "b"]});
    assert_eq!(
        unmet(&two, &json!({"b": 1})),
        [missing("/a", "/required", json!(["a", "b"]))]
    );
    assert_eq!(
        unmet(&two, &json!({})),
        [
            missing("/a", "/required", json!(["a", "b"])),
            missing("/b", "/required", json!(["a", "b"]))
        ]
    );
    let inner = json!({"properties": {"o": {"required": ["x"]}}});
    assert_eq!(
        unmet(&inner, &json!({"o": {}})),
        [missing("/o/x", "/properties/o/required", json!(["x"]))]
    );
    let slash = json!({"required": ["a/b"]});
    assert_eq!(
        unmet(&slash, &json!({})),
        [missing("/a~1b", "/required", json!(["a/b"]))]
    );
}

/// A key that holds null is there, and a key that is not there fails no keyword but one that
/// requires it.
///
/// Scenario: an object that requires `a` is given `a` as null; an object whose `a` is text and
/// whose `b` is a number is given neither.
///
/// Expected behavior:
/// - both pass.
#[test]
fn a_key_that_holds_null_is_there_and_one_that_is_not_fails_only_what_requires_it() {
    assert_eq!(unmet(&json!({"required": ["a"]}), &json!({"a": null})), []);
    let typed = json!({"properties": {"a": {"type": "string"}, "b": {"type": "number"}}});
    assert_eq!(unmet(&typed, &json!({})), []);
}

/// A key that another key requires is missing at the key, in either draft, and Draft 7's
/// `dependencies` is judged in a 2020-12 schema too, as the package keeps it.
///
/// Scenario: `dependentRequired`, Draft 7's `dependencies`, and `dependencies` in a 2020-12
/// schema, say that `a` requires `b`, and are given `a` alone.
///
/// Expected behavior:
/// - each gives one unmet at `/b`, with its own keyword and `Missing`.
#[test]
fn a_key_that_another_requires_is_missing_at_the_key() {
    let needs = json!({"a": ["b"]});
    let later = json!({"dependentRequired": needs});
    let draft_7 =
        json!({"$schema": "http://json-schema.org/draft-07/schema#", "dependencies": needs});
    let kept = json!({"dependencies": needs});
    for (schema, keyword) in [
        (later, "dependentRequired"),
        (draft_7, "dependencies"),
        (kept, "dependencies"),
    ] {
        let one = Unmet {
            at: crate::at("/b"),
            keyword: keyword.to_owned(),
            keyword_at: Pointer::root().key(keyword),
            expected: Some(needs.clone()),
            found: Found::Missing,
            of_a_key: false,
        };
        assert_eq!(unmet(&schema, &json!({"a": 1})), [one], "{schema}");
    }
}
