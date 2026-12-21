// SPDX-License-Identifier: Apache-2.0
//! Each keyword of the language of types, each refinement and each other keyword that refuses a
//! value: a value that passes, and one that does not, with every field of what it does not meet.

use found::Found;
use kinegraph_validator::Unmet;
use serde_json::{Value, json};

use crate::unmet;

/// Returns the kind that `name` writes, as a row of these tables writes it.
fn found(name: &Value) -> Found {
    match name.as_str() {
        Some("Null") => Found::Null,
        Some("Boolean") => Found::Boolean,
        Some("Number") => Found::Number,
        Some("String") => Found::String,
        Some("Array") => Found::Array,
        Some("Object") => Found::Object,
        Some("Missing") => Found::Missing,
        Some(_) | None => panic!("no kind is written as {name}"),
    }
}

/// Checks each row, written as a schema, a value that passes it, a value that does not, and the
/// one keyword that the second does not meet: where in the value, the keyword, where in the
/// schema, what the schema holds there, and the kind of value found.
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
            found: found(kind),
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
        [{"type": "null"}, null, 0, "", "type", "/type", "null", "Number"],
        [{"type": "boolean"}, true, "true", "", "type", "/type", "boolean", "String"],
        [{"type": "integer"}, 1, 1.5, "", "type", "/type", "integer", "Number"],
        [{"type": "number"}, 1.5, "1", "", "type", "/type", "number", "String"],
        [{"type": "string"}, "a", 1, "", "type", "/type", "string", "Number"],
        [{"type": "object"}, {}, null, "", "type", "/type", "object", "Null"],
        [{"enum": ["a", "b"]}, "b", "c", "", "enum", "/enum", ["a", "b"], "String"],
        [{"const": "a"}, "a", "b", "", "const", "/const", "a", "String"],
        [{"type": "array", "items": {"type": "integer"}}, [1, 2], [1, "2"], "/1", "type", "/items/type", "integer", "String"],
        [{"properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "String"],
        [{"required": ["a"]}, {"a": 1}, {}, "/a", "required", "/required", ["a"], "Missing"],
        [{"properties": {"a": {}}, "additionalProperties": false}, {"a": 1}, {"a": 1, "b": true}, "/b", "additionalProperties", "/additionalProperties", false, "Boolean"],
        [{"additionalProperties": {"type": "integer"}}, {"a": 1}, {"a": "x"}, "/a", "type", "/additionalProperties/type", "integer", "String"],
        [{"type": ["string", "null"]}, null, 1, "", "type", "/type", ["string", "null"], "Number"],
        [{"anyOf": [{"type": "string"}, {"type": "null"}]}, null, 1, "", "anyOf", "/anyOf", [{"type": "string"}, {"type": "null"}], "Number"],
        [{"oneOf": [{"properties": {"k": {"const": "a"}}, "required": ["k"]}, {"properties": {"k": {"const": "b"}}, "required": ["k"]}]}, {"k": "a"}, {"k": "c"},
            "", "oneOf", "/oneOf", [{"properties": {"k": {"const": "a"}}, "required": ["k"]}, {"properties": {"k": {"const": "b"}}, "required": ["k"]}], "Object"],
        [{"$defs": {"id": {"type": "integer"}}, "properties": {"a": {"$ref": "#/$defs/id"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/$defs/id/type", "integer", "String"],
        [{"$id": "https://example.com/root.json", "properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "String"],
        [{"$id": "root.json", "properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "String"],
        [{"$id": "HTTPS://Example.com/a/../root.json", "properties": {"a": {"type": "integer"}}}, {"a": 1}, {"a": "1"}, "/a", "type", "/properties/a/type", "integer", "String"]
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
        [{"pattern": "^a"}, "ab", "ba", "", "pattern", "/pattern", "^a", "String"],
        [{"minLength": 2}, "ab", "a", "", "minLength", "/minLength", 2, "String"],
        [{"maxLength": 1}, "a", "ab", "", "maxLength", "/maxLength", 1, "String"],
        [{"minimum": 1}, 1, 0, "", "minimum", "/minimum", 1, "Number"],
        [{"maximum": 1}, 1, 2, "", "maximum", "/maximum", 1, "Number"],
        [{"exclusiveMinimum": 1}, 2, 1, "", "exclusiveMinimum", "/exclusiveMinimum", 1, "Number"],
        [{"exclusiveMaximum": 1}, 0, 1, "", "exclusiveMaximum", "/exclusiveMaximum", 1, "Number"],
        [{"multipleOf": 2}, 4, 3, "", "multipleOf", "/multipleOf", 2, "Number"],
        [{"minItems": 1}, [1], [], "", "minItems", "/minItems", 1, "Array"],
        [{"maxItems": 1}, [1], [1, 2], "", "maxItems", "/maxItems", 1, "Array"],
        [{"uniqueItems": true}, [1, 2], [1, 1], "", "uniqueItems", "/uniqueItems", true, "Array"],
        [{"minProperties": 1}, {"a": 1}, {}, "", "minProperties", "/minProperties", 1, "Object"],
        [{"maxProperties": 1}, {"a": 1}, {"a": 1, "b": 2}, "", "maxProperties", "/maxProperties", 1, "Object"],
        [{"contains": {"type": "string"}}, [1, "a"], [1], "", "contains", "/contains", {"type": "string"}, "Array"]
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
        [{"allOf": [{"type": "integer"}, {"minimum": 1}]}, 1, 0, "", "minimum", "/allOf/1/minimum", 1, "Number"],
        [{"not": {"type": "string"}}, 1, "a", "", "not", "/not", {"type": "string"}, "String"],
        [{"if": {"type": "integer"}, "then": {"minimum": 1}, "else": {"type": "string"}}, 1, 0, "", "minimum", "/then/minimum", 1, "Number"],
        [{"prefixItems": [{"type": "string"}], "items": false}, ["a"], ["a", 1], "/1", "false", "/items", false, "Number"],
        [{"properties": {"a": false}}, {}, {"a": 1}, "/a", "false", "/properties/a", false, "Number"],
        [{"properties": {"a": {}}, "unevaluatedProperties": false}, {"a": 1}, {"a": 1, "b": []}, "/b", "unevaluatedProperties", "/unevaluatedProperties", false, "Array"]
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
