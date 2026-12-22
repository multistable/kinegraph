// SPDX-License-Identifier: Apache-2.0
//! What each keyword that a value does not meet expected, and the kind of value found there, said once in our words.

use serde_json::{Value, json};

use crate::unmet;

/// Each keyword that a value does not meet says what it expected in one phrase of ours.
///
/// Scenario: for each keyword that can refuse a value, a schema that holds it is given a value
/// that does not meet it; and a schema that leads through a `$ref` to a draft's own schema is
/// given a value that the draft's schema refuses.
///
/// Expected behavior:
/// - the first unmet says the phrase of its row: each type in our words, each bound with its
///   number, each key and item with what the schema asks of it, and a keyword under
///   `propertyNames`, through a `$ref` too, of the object's every key;
/// - a keyword in a draft's own schema, whose value this schema does not hold, is said by its
///   name.
#[test]
fn each_keyword_that_a_value_does_not_meet_says_what_it_expected() {
    let rows = json!([
        [{"type": "integer"}, "1", "an integer"],
        [{"type": ["string", "null"]}, 1, "text or null"],
        [{"type": ["array", "object", "boolean"]}, 1, "a list, an object or a boolean"],
        [{"type": "number"}, true, "a number"],
        [{"enum": ["a", "b"]}, "c", "one of [\"a\",\"b\"]"],
        [{"const": 3}, 4, "the value 3"],
        [{"required": ["id"]}, {}, "this key, which is required"],
        [{"dependentRequired": {"a": ["b"]}}, {"a": 1}, "this key, which a key beside it requires"],
        [{"additionalProperties": false}, {"a": 1}, "no key of this name"],
        [{"properties": {"a": false}}, {"a": 1}, "no value"],
        [{"minimum": 1}, 0, "a number of at least 1"],
        [{"maximum": 1.5}, 2, "a number of at most 1.5"],
        [{"exclusiveMinimum": 1}, 1, "a number above 1"],
        [{"exclusiveMaximum": 1}, 1, "a number below 1"],
        [{"multipleOf": 5}, 7, "a multiple of 5"],
        [{"minLength": 2}, "a", "text of at least 2 characters"],
        [{"maxLength": 1}, "ab", "text of at most 1 character"],
        [{"pattern": "^a"}, "b", "text in which the pattern \"^a\" is found"],
        [{"minItems": 1}, [], "a list of at least 1 item"],
        [{"maxItems": 0}, [1], "a list of at most 0 items"],
        [{"uniqueItems": true}, [1, 1], "a list whose items all differ"],
        [{"minProperties": 1}, {}, "an object of at least 1 key"],
        [{"maxProperties": 0}, {"a": 1}, "an object of at most 0 keys"],
        [{"contains": {"const": 1}}, [2], "a list with an item that the schema of \"contains\" takes"],
        [{"contains": {"const": 1}, "minContains": 2}, [1], "a list of at least 2 items that the schema of \"contains\" takes"],
        [{"contains": {"const": 1}, "maxContains": 1}, [1, 1], "a list of at most 1 item that the schema of \"contains\" takes"],
        [{"not": {"type": "string"}}, "a", "a value that the schema of \"not\" does not take"],
        [{"anyOf": [{"type": "string"}, {"type": "null"}]}, 1, "a value that a schema of \"anyOf\" takes"],
        [{"oneOf": [{"type": "integer"}, {"type": "number"}]}, 1, "a value that exactly one schema of \"oneOf\" takes"],
        [{"prefixItems": [{}], "unevaluatedItems": false}, [1, 2], "no item past those that the schema names"],
        [{"propertyNames": {"pattern": "^x-"}}, {"y": 1}, "an object whose every key is text in which the pattern \"^x-\" is found"],
        [{"propertyNames": {"$ref": "#/$defs/short"}, "$defs": {"short": {"maxLength": 1}}}, {"ab": 1}, "an object whose every key is text of at most 1 character"],
        [{"propertyNames": false}, {"a": 1}, "an object of no key"]
    ]);
    for row in rows.as_array().unwrap() {
        let (schema, value, said) = (&row[0], &row[1], row[2].as_str().unwrap());
        let unmet = unmet(schema, value);
        assert_eq!(unmet[0].expectation(), said, "{schema}");
    }
    let drafted = json!({"$ref": "https://json-schema.org/draft/2020-12/schema"});
    let unmet = unmet(&drafted, &json!({"type": 1}));
    let keyword = Value::from(unmet[0].keyword.as_str());
    assert_eq!(unmet[0].expectation(), format!("what {keyword} says"));
}

/// The kind of value found where a keyword is not met is said in the words of its type, and none is said where no value stands.
///
/// Scenario: a value of each of JSON's six kinds is given to a schema whose `type` none of them meets; and an object that lacks a key is given to a schema that requires it.
///
/// Expected behavior:
/// - each kind is said as its type is: `null`, `a boolean`, `a number`, `text`, `a list` and `an object`;
/// - the key that is not there is said by none.
#[test]
fn what_is_found_is_said_in_the_words_of_its_type() {
    let schema = json!({"type": "integer"});
    let values = [
        json!(null),
        json!(true),
        json!(1.5),
        json!("a"),
        json!([]),
        json!({}),
    ];
    let found: Vec<Option<&str>> = (values.iter())
        .map(|value| unmet(&schema, value)[0].found_in_words())
        .collect();
    let said = [
        "null",
        "a boolean",
        "a number",
        "text",
        "a list",
        "an object",
    ];
    assert_eq!(found, said.map(Some));
    let missing = unmet(&json!({"required": ["id"]}), &json!({}));
    assert_eq!(missing[0].found_in_words(), None);
}
