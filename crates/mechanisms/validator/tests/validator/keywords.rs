// SPDX-License-Identifier: Apache-2.0
//! Each keyword of the language of types, each refinement and each other keyword that refuses a
//! value: a value that passes, and one that does not, with every field of what it does not meet.

use found::Found;
use kinegraph_validator::Unmet;
use serde_json::{Value, json};

use crate::unmet;

/// Checks each row, written as a schema, a value that passes it, a value that does not, and the
/// one keyword that the second does not meet: where in the value, the keyword, where in the
/// schema, what the schema holds there, and the kind of value found, in `Found`'s own word.
fn check(rows: &Value) {
    for row in rows.as_array().unwrap() {
        let [
            schema,
            passes,
            fails,
            at,
            keyword,
            keyword_at,
            expected,
            kind,
        ] = <&[Value; 8]>::try_from(row.as_array().unwrap().as_slice()).unwrap();
        assert_eq!(unmet(schema, passes), [], "{schema} takes {passes}");
        let one = Unmet {
            at: crate::at(at.as_str().unwrap()),
            keyword: keyword.as_str().unwrap().to_owned(),
            keyword_at: crate::at(keyword_at.as_str().unwrap()),
            expected: Some(expected.clone()),
            found: serde_json::from_value::<Found>(kind.clone()).unwrap(),
            of_a_key: false,
        };
        assert_eq!(unmet(schema, fails), [one], "{schema} refuses {fails}");
    }
}

/// Each keyword of the language of types passes a value of its type and refuses another, at
/// the pointers into the value and into the schema where it stands.
///
/// Scenario: a schema for each row of the language's table: null, boolean, integer, number,
/// text, an object given null, fixed values with `enum` and with `const`, a list with `items`, an object with
/// `properties`, `required` and `additionalProperties`, a type or null in both forms, a tagged
/// union with `oneOf`, a named type with `$ref` into `$defs`, and an object under a root that
/// states `$id`: absolute, relative, or absolute and written in a form that the package
/// normalizes.
///
/// Expected behavior:
/// - a value of the type passes;
/// - another gives one keyword that it does not meet, with the keyword's value and the kind of
///   value found.
#[test]
fn each_keyword_of_the_language_passes_its_type_and_refuses_another() {
    check(&json!([
        [{"type": "null"}, null, 0, "", "type", "/type", "null", "number"],
        [{"type": "boolean"}, true, "true", "", "type", "/type", "boolean", "string"],
        [{"type": "integer"}, 1, 1.5, "", "type", "/type", "integer", "number"],
        [{"type": "number"}, 1.5, "1", "", "type", "/type", "number", "string"],
        [{"type": "string"}, "a", 1, "", "type", "/type", "string", "number"],
        [{"type": "object"}, {}, null, "", "type", "/type", "object", "null"],
        [{"enum": ["a", "b"]}, "b", "c", "", "enum", "/enum", ["a", "b"], "string"],
        [{"const": "a"}, "a", "b", "", "const", "/const", "a", "string"],
        [{"type": "array", "items": {"type": "integer"}}, [1, 2], [1, "2"], "/1", "type", "/items/type", "integer", "string"],
        [{"properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "string"],
        [{"required": ["a"]}, {"a": 1}, {}, "/a", "required", "/required", ["a"], "missing"],
        [{"properties": {"a": {}}, "additionalProperties": false}, {"a": 1}, {"a": 1, "b": true}, "/b", "additionalProperties", "/additionalProperties", false, "boolean"],
        [{"additionalProperties": {"type": "integer"}}, {"a": 1}, {"a": "x"}, "/a", "type", "/additionalProperties/type", "integer", "string"],
        [{"type": ["string", "null"]}, null, 1, "", "type", "/type", ["string", "null"], "number"],
        [{"anyOf": [{"type": "string"}, {"type": "null"}]}, null, 1, "", "anyOf", "/anyOf", [{"type": "string"}, {"type": "null"}], "number"],
        [{"oneOf": [{"properties": {"k": {"const": "a"}}, "required": ["k"]}, {"properties": {"k": {"const": "b"}}, "required": ["k"]}]}, {"k": "a"}, {"k": "c"},
            "", "oneOf", "/oneOf", [{"properties": {"k": {"const": "a"}}, "required": ["k"]}, {"properties": {"k": {"const": "b"}}, "required": ["k"]}], "object"],
        [{"$defs": {"id": {"type": "integer"}}, "properties": {"a": {"$ref": "#/$defs/id"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/$defs/id/type", "integer", "string"],
        [{"$id": "https://example.com/root.json", "properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "string"],
        [{"$id": "root.json", "properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "string"],
        [{"$id": "HTTPS://Example.com/a/../root.json", "properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "string"]
    ]));
}

/// A `$ref` into a key that holds `~` is followed whether the reference escapes the `~` or not,
/// and the keyword reached through it stands at the key written as the RFC writes it.
///
/// Scenario: a property refers to the named type `a~b` under `$defs`, once by `#/$defs/a~0b`, as
/// RFC 6901 writes the key, and once by `#/$defs/a~b`, with the `~` as the schema wrote it; and
/// a property refers to the named type `~~0` by `#/$defs/~~0`, whose second `~` begins no
/// escape. Each is given text where the named type is an integer.
///
/// Expected behavior:
/// - each of the first two refuses the text by `type`, at `/$defs/a~0b/type` in the schema,
///   which holds `integer`;
/// - the third refuses it by `type`, at `/$defs/~0~00/type`, which holds `integer`.
#[test]
fn a_reference_to_a_key_that_holds_a_tilde_is_followed_however_it_is_written() {
    check(&json!([
        [{"$defs": {"a~b": {"type": "integer"}}, "properties": {"a": {"$ref": "#/$defs/a~0b"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/$defs/a~0b/type", "integer", "string"],
        [{"$defs": {"a~b": {"type": "integer"}}, "properties": {"a": {"$ref": "#/$defs/a~b"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/$defs/a~0b/type", "integer", "string"],
        [{"$defs": {"~~0": {"type": "integer"}}, "properties": {"a": {"$ref": "#/$defs/~~0"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/$defs/~0~00/type", "integer", "string"],
    ]));
}

/// Each refinement passes a value within it and refuses one past it.
///
/// Scenario: a pattern, a length, a range, `multipleOf`, a count of items, `uniqueItems`, a
/// count of keys and `contains`.
///
/// Expected behavior:
/// - a value within the refinement passes;
/// - one past it gives the refinement as the one keyword that it does not meet.
#[test]
fn each_refinement_passes_a_value_within_it_and_refuses_one_past_it() {
    check(&json!([
        [{"pattern": "^a"}, "ab", "ba", "", "pattern", "/pattern", "^a", "string"],
        [{"minLength": 2}, "ab", "a", "", "minLength", "/minLength", 2, "string"],
        [{"maxLength": 1}, "a", "ab", "", "maxLength", "/maxLength", 1, "string"],
        [{"minimum": 1}, 1, 0, "", "minimum", "/minimum", 1, "number"],
        [{"maximum": 1}, 1, 2, "", "maximum", "/maximum", 1, "number"],
        [{"exclusiveMinimum": 1}, 2, 1, "", "exclusiveMinimum", "/exclusiveMinimum", 1, "number"],
        [{"exclusiveMaximum": 1}, 0, 1, "", "exclusiveMaximum", "/exclusiveMaximum", 1, "number"],
        [{"multipleOf": 2}, 4, 3, "", "multipleOf", "/multipleOf", 2, "number"],
        [{"minItems": 1}, [1], [], "", "minItems", "/minItems", 1, "array"],
        [{"maxItems": 1}, [1], [1, 2], "", "maxItems", "/maxItems", 1, "array"],
        [{"uniqueItems": true}, [1, 2], [1, 1], "", "uniqueItems", "/uniqueItems", true, "array"],
        [{"minProperties": 1}, {"a": 1}, {}, "", "minProperties", "/minProperties", 1, "object"],
        [{"maxProperties": 1}, {"a": 1}, {"a": 1, "b": 2}, "", "maxProperties", "/maxProperties", 1, "object"],
        [{"contains": {"type": "string"}}, [1, "a"], [1], "", "contains", "/contains", {"type": "string"}, "array"]
    ]));
}

/// Each keyword that says what the language cannot passes a value and refuses another.
///
/// Scenario: `allOf`, `not`, `if` with `then`, `prefixItems` with `items` that is `false`, a
/// property whose schema is `false`, and `unevaluatedProperties`.
///
/// Expected behavior:
/// - a value that meets the keyword passes;
/// - one that does not gives one keyword, the one inside `allOf` and `then` that it does not
///   meet, and `false` for a schema that is `false`.
#[test]
fn each_other_keyword_passes_a_value_and_refuses_another() {
    check(&json!([
        [{"allOf": [{"type": "integer"}, {"minimum": 1}]}, 1, 0, "", "minimum", "/allOf/1/minimum", 1, "number"],
        [{"not": {"type": "string"}}, 1, "a", "", "not", "/not", {"type": "string"}, "string"],
        [{"if": {"type": "integer"}, "then": {"minimum": 1}, "else": {"type": "string"}}, 1, 0, "", "minimum", "/then/minimum", 1, "number"],
        [{"prefixItems": [{"type": "string"}], "items": false}, ["a"], ["a", 1], "/1", "false", "/items", false, "number"],
        [{"properties": {"a": false}}, {}, {"a": 1}, "/a", "false", "/properties/a", false, "number"],
        [{"properties": {"a": {}}, "unevaluatedProperties": false}, {"a": 1}, {"a": 1, "b": []}, "/b", "unevaluatedProperties", "/unevaluatedProperties", false, "array"]
    ]));
}

/// A schema that names no type takes every value.
///
/// Scenario: `{}` is given null, a boolean, a number, text, a list and an object.
///
/// Expected behavior:
/// - each value passes.
#[test]
fn a_schema_that_names_no_type_takes_every_value() {
    for value in [
        json!(null),
        json!(false),
        json!(1.5),
        json!("a"),
        json!([1]),
        json!({"a": 1}),
    ] {
        assert_eq!(unmet(&json!({}), &value), [], "{{}} takes {value}");
    }
}
