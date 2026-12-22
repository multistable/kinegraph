// SPDX-License-Identifier: Apache-2.0
//! The one order of what a value does not meet: by pointer into the value, then by pointer into
//! the schema, step by step, with an index read as a number, then by the keyword, and then this
//! schema's keyword before a draft's own; two that tie there are equal, since what is found is
//! read from the value at their one place; and no order of keys changes it.

use found::Found;
use kinegraph_validator::{Unmet, Validator};
use pointer::Pointer;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use proptest::prop_assert_eq;
use proptest::sample::select;
use proptest::test_runner::{Config, TestRunner};
use serde_json::{Map, Value, json};

use crate::unmet;

/// Returns `value` with the keys of each of its objects in the reverse order, at every depth.
fn reversed(value: &Value) -> Value {
    match value {
        Value::Array(items) => Value::Array(items.iter().map(reversed).collect()),
        Value::Object(keys) => Value::Object(
            (keys.iter().rev())
                .map(|(key, value)| (key.clone(), reversed(value)))
                .collect::<Map<_, _>>(),
        ),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

/// What a value does not meet comes by its pointer into the value, then by the keyword's pointer
/// into the schema, and the first of them is the one that describes the value.
///
/// Scenario: an object is given a value of the wrong type at the keys `5`, `9`, `10`, the empty
/// key, `/`, `05`, `a`, `a/b`, `a~b` and `~1`, no key that it requires, a list with items of the
/// wrong type at indexes 2 and 10, and a number that meets neither of two refinements.
///
/// Expected behavior:
/// - the keys written as whole numbers with no leading zero come first, by their number: `/5`,
///   `/9`, `/10`;
/// - the other keys come by their text: the empty key, `/`, `05`, `a`, `a/b`, `a~b`, then `/c`,
///   `/list/2` and `/list/10`, index 2 before index 10, `/n` twice, by `minimum` before
///   `multipleOf`, and last `~1`;
/// - the first is the type at `/5`.
#[test]
fn what_a_value_does_not_meet_comes_by_pointer_into_the_value_then_into_the_schema() {
    let schema = json!({
        "required": ["c"],
        "properties": {
            "n": {"multipleOf": 2, "minimum": 5},
            "list": {"items": {"type": "integer"}},
            "~1": {"type": "integer"},
            "a~b": {"type": "integer"},
            "a/b": {"type": "integer"},
            "a": {"type": "integer"},
            "05": {"type": "integer"},
            "/": {"type": "integer"},
            "": {"type": "integer"},
            "10": {"type": "integer"},
            "9": {"type": "integer"},
            "5": {"type": "integer"}
        }
    });
    let value = json!({
        "n": 3,
        "list": [0, 1, "2", 3, 4, 5, 6, 7, 8, 9, "10"],
        "~1": "w",
        "a~b": "y",
        "a/b": "z",
        "a": "x",
        "05": "v",
        "/": "u",
        "": "t",
        "10": "s",
        "9": "r",
        "5": "q"
    });
    let pointers: Vec<(Pointer, Pointer)> = (unmet(&schema, &value).into_iter())
        .map(|each| (each.at, each.keyword_at))
        .collect();
    let expected = [
        ("/5", "/properties/5/type"),
        ("/9", "/properties/9/type"),
        ("/10", "/properties/10/type"),
        ("/", "/properties//type"),
        ("/~1", "/properties/~1/type"),
        ("/05", "/properties/05/type"),
        ("/a", "/properties/a/type"),
        ("/a~1b", "/properties/a~1b/type"),
        ("/a~0b", "/properties/a~0b/type"),
        ("/c", "/required"),
        ("/list/2", "/properties/list/items/type"),
        ("/list/10", "/properties/list/items/type"),
        ("/n", "/properties/n/minimum"),
        ("/n", "/properties/n/multipleOf"),
        ("/~01", "/properties/~01/type"),
    ]
    .map(|(at, keyword_at)| (crate::at(at), crate::at(keyword_at)));
    assert_eq!(pointers, expected);
    let first = Unmet {
        at: crate::at("/5"),
        keyword: "type".to_owned(),
        keyword_at: crate::at("/properties/5/type"),
        expected: Some(json!("integer")),
        found: Found::String,
        of_a_key: false,
    };
    assert_eq!(unmet(&schema, &value).first(), Some(&first));
}

/// Returns an unmet at `at`, of `keyword` at `keyword_at`, which holds `expected`, with `found`.
fn tied(at: &str, keyword: &str, keyword_at: &str, expected: Option<Value>, found: Found) -> Unmet {
    Unmet {
        at: crate::at(at),
        keyword: keyword.to_owned(),
        keyword_at: crate::at(keyword_at),
        expected,
        found,
        of_a_key: false,
    }
}

/// Returns schemas that give two unmets at one pointer into the value and one into the schema,
/// each with its value and what it does not meet, in order.
fn ties() -> [(Value, Value, Vec<Unmet>); 5] {
    let own = json!([{"type": "integer"}, {"type": "boolean"}]);
    let integer = Some(json!("integer"));
    let anyof = "/properties/type/anyOf";
    let simple = "/$defs/simpleTypes/enum";
    let additional = "/$defs/t/additionalProperties";
    let named = "additionalProperties";
    let no = Some(json!(false));
    [
        (
            json!({
                "$ref": "https://json-schema.org/draft/2020-12/schema",
                "properties": {"type": {"anyOf": own}}
            }),
            json!({"type": "x"}),
            vec![
                tied("/type", "anyOf", anyof, Some(own.clone()), Found::String),
                tied("/type", "anyOf", anyof, None, Found::String),
            ],
        ),
        (
            json!({
                "$defs": {"simpleTypes": {"enum": ["a"]}},
                "dependentSchemas": {
                    "p": {"$ref": "#/$defs/simpleTypes"},
                    "q": {"$ref": "https://json-schema.org/draft/2020-12/meta/validation#/$defs/simpleTypes"}
                }
            }),
            json!({"p": 1, "q": 2}),
            vec![
                tied("", "enum", simple, Some(json!(["a"])), Found::Object),
                tied("", "enum", simple, None, Found::Object),
            ],
        ),
        (
            json!({"propertyNames": {"$ref": "#"}, "type": "integer"}),
            json!({"a": 1}),
            vec![
                tied("", "type", "/type", integer.clone(), Found::Object),
                Unmet {
                    of_a_key: true,
                    ..tied("", "type", "/type", integer.clone(), Found::Object)
                },
            ],
        ),
        (
            json!({
                "$defs": {"t": {"additionalProperties": false}},
                "dependentSchemas": {
                    "p": {"$ref": "#/$defs/t"},
                    "q": {"properties": {"p": {"$ref": "#/$defs/t/additionalProperties"}}}
                }
            }),
            json!({"p": 1, "q": 2}),
            vec![
                tied("/p", named, additional, no.clone(), Found::Number),
                tied("/p", "false", additional, no.clone(), Found::Number),
                tied("/q", named, additional, no, Found::Number),
            ],
        ),
        (
            json!({
                "propertyNames": {"$ref": "#/$defs/s"},
                "$ref": "#/$defs/s",
                "$defs": {"s": {"enum": [1]}}
            }),
            json!({"a": 1}),
            vec![
                tied("", "enum", "/$defs/s/enum", Some(json!([1])), Found::Object),
                Unmet {
                    of_a_key: true,
                    ..tied("", "enum", "/$defs/s/enum", Some(json!([1])), Found::Object)
                },
            ],
        ),
    ]
}

/// At one pointer into the value and one into the schema, the keyword's text orders, then a
/// keyword that this schema writes comes before one that a draft's own schema writes, then one
/// of the value before one of a key, and two
/// that tie there are equal, since what is found is read at their one place, whatever the order
/// of the schema's keys.
///
/// Scenario: each schema below, as written and with its keys turned at every depth, is given its
/// value:
/// - a `$ref` to the 2020-12 draft's own schema beside `properties` that hold an `anyOf` for
///   `type` as the draft's own schema does, given a `type` that is text, which meets neither;
/// - `dependentSchemas` whose two schemas each refer to a `simpleTypes`, one in this schema and
///   one in a draft's own, given both keys;
/// - `propertyNames` that refers to the root, whose `type` is `integer`, given an object with
///   one key, so that the root's `type` refuses the object, and the key, as text;
/// - `dependentSchemas` whose `p` refers to a schema whose `additionalProperties` is `false`, and
///   whose `q` refers, for its property `p`, to that `false` itself, given both keys;
/// - `propertyNames` and the root each refer to one `enum` of `1`, given an object with one
///   key, which the package gives as the key's first.
///
/// Expected behavior:
/// - the first gives two at `/type` with `anyOf` at `/properties/type/anyOf`, this schema's
///   first, with its value, and then the draft's, with none;
/// - the second gives two at the root with `enum` at `/$defs/simpleTypes/enum`, this schema's
///   first, and then the draft's;
/// - the third gives two at the root with `type` at `/type` and `integer`, each found as
///   `Object`, the kind of the value at the root: that of the object first, and then that of
///   the key;
/// - the fourth gives two at `/p` with `/$defs/t/additionalProperties` and `false`, the one
///   named `additionalProperties` first and then the one named `false`, and then one at `/q`;
/// - the fifth gives two at the root with `enum` at `/$defs/s/enum`, that of the object first,
///   and then that of the key;
/// - each list is the same with the schema's keys turned.
#[test]
fn at_one_place_the_keyword_then_this_schema_s_order() {
    for (schema, value, expected) in ties() {
        assert_eq!(unmet(&schema, &value), expected, "{schema}");
        assert_eq!(
            unmet(&reversed(&schema), &value),
            expected,
            "{schema} turned"
        );
    }
}

/// Returns the values that the property is checked over: objects with up to six of the keys
/// that its schema names, or does not, each holding a value of any kind, two deep.
fn values() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        Just(Value::Null),
        any::<bool>().prop_map(Value::Bool),
        any::<i8>().prop_map(Value::from),
        (-4.0f64..4.0).prop_map(Value::from),
        "[a-c]{0,3}".prop_map(Value::String),
    ];
    let item = leaf.prop_recursive(2, 12, 3, |inner| vec(inner, 0..4).prop_map(Value::Array));
    let key = select(&["a", "b", "c", "2", "10", "z"][..]);
    vec((key, item), 0..7).prop_map(|pairs| {
        Value::Object(
            pairs
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    })
}

/// No order of keys, in the schema or in the value, changes what a value does not meet or the
/// order in which it comes.
///
/// Scenario: 256 generated objects, each validated as generated and with its keys reversed at
/// every depth, against a schema of many keywords and against the same schema with its keys
/// reversed at every depth.
///
/// Expected behavior:
/// - the four lists are the same.
#[test]
fn no_order_of_keys_changes_what_a_value_does_not_meet() {
    let schema = json!({
        "type": "object",
        "required": ["a", "b"],
        "minProperties": 2,
        "properties": {
            "a": {"type": "string", "maxLength": 2},
            "b": {"type": "integer", "minimum": 0},
            "c": {"type": "array", "items": {"type": "integer"}, "maxItems": 2},
            "10": {"enum": [1, 2]},
            "2": {"const": null}
        },
        "additionalProperties": false
    });
    let as_written = Validator::new(&schema).unwrap();
    let turned = Validator::new(&reversed(&schema)).unwrap();
    TestRunner::new(Config {
        failure_persistence: None,
        ..Config::default()
    })
    .run(&values(), |value| {
        let unmet = as_written.unmet(&value);
        prop_assert_eq!(&turned.unmet(&value), &unmet);
        prop_assert_eq!(&as_written.unmet(&reversed(&value)), &unmet);
        prop_assert_eq!(&turned.unmet(&reversed(&value)), &unmet);
        Ok(())
    })
    .unwrap();
}
