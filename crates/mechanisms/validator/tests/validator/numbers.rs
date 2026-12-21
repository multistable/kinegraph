// SPDX-License-Identifier: Apache-2.0
//! Numbers are one kind of value: `1` and `1.0` are the same value, and no value changes its
//! type to be validated.

use json_strategies::lookalikes;
use serde_json::json;

use crate::unmet;

/// A whole number written with a fraction is an integer, and one with a fraction is not.
///
/// Scenario: `"type": "integer"`, in the 2020-12 draft and in Draft 7, is given `1.0` and `1.5`.
///
/// Expected behavior:
/// - `1.0` passes both;
/// - `1.5` passes neither.
#[test]
fn a_whole_number_written_with_a_fraction_is_an_integer() {
    let draft_7 = json!({"$schema": "http://json-schema.org/draft-07/schema#", "type": "integer"});
    for schema in [json!({"type": "integer"}), draft_7] {
        assert_eq!(unmet(&schema, &json!(1.0)), [], "{schema} takes 1.0");
        assert_eq!(unmet(&schema, &json!(1.5)).len(), 1, "{schema} refuses 1.5");
    }
}

/// `1` and `1.0` are one value wherever values are compared.
///
/// Scenario: `const` and `enum` that write one form are given the other, and `uniqueItems` is
/// given a list of the two.
///
/// Expected behavior:
/// - `const` and `enum` pass either form;
/// - `uniqueItems` refuses the list, whose two items are one value.
#[test]
fn one_and_one_point_zero_are_one_value() {
    for (schema, value) in [
        (json!({"const": 1}), json!(1.0)),
        (json!({"const": 1.0}), json!(1)),
        (json!({"enum": [1, "a"]}), json!(1.0)),
        (json!({"enum": [1.0]}), json!(1)),
    ] {
        assert_eq!(unmet(&schema, &value), [], "{schema} takes {value}");
    }
    assert_eq!(
        unmet(&json!({"uniqueItems": true}), &json!([1, 1.0])).len(),
        1
    );
}

/// No value changes its type to be validated: text that writes a number is not a number, a
/// boolean is neither a number nor text, and no side of a pair that looks alike is the other.
///
/// Scenario: `"type": "number"`, `"type": "boolean"`, `"type": "string"` and `"type": "null"` are
/// given text, a number, a boolean and an empty text that would pass if they were read as
/// another type; and for each of the ten pairs of `json_strategies::lookalikes`, a `const` of
/// each side is given the other.
///
/// Expected behavior:
/// - each is refused.
#[test]
fn no_value_changes_its_type_to_be_validated() {
    for (one, other) in lookalikes() {
        for (constant, value) in [(&one, &other), (&other, &one)] {
            let schema = json!({"const": constant});

            assert_eq!(unmet(&schema, value).len(), 1, "{schema} refuses {value}");
        }
    }
    for (schema, value) in [
        (json!({"type": "number"}), json!("1")),
        (json!({"type": "boolean"}), json!(1)),
        (json!({"type": "string"}), json!(false)),
        (json!({"type": "null"}), json!("")),
    ] {
        assert_eq!(unmet(&schema, &value).len(), 1, "{schema} refuses {value}");
    }
}
