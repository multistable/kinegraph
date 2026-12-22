// SPDX-License-Identifier: Apache-2.0
//! The two drafts that are read: a schema means the same in either, a keyword that only
//! describes refuses no value in either, no other draft is read, and a schema's draft is read
//! from its root.

use kinegraph_validator::{Draft, Unread, Validator, draft};
use serde_json::{Value, json};

use crate::unmet;

/// What Draft 7's `$schema` writes.
const DRAFT_7: &str = "http://json-schema.org/draft-07/schema#";

/// Returns `schema` with Draft 7's `$schema` added.
fn draft_7(schema: &Value) -> Value {
    let mut schema = schema.clone();
    if let Some(keys) = schema.as_object_mut() {
        keys.insert("$schema".to_owned(), json!(DRAFT_7));
    }
    schema
}

/// `format` refuses no value, in either draft, whatever it names.
///
/// Scenario: `format` names `email`, `date-time`, `uri` and `regex`, in the 2020-12 draft and in
/// Draft 7, and is given text that is none of them, and a number.
///
/// Expected behavior:
/// - every value passes.
#[test]
fn format_refuses_no_value_in_either_draft() {
    for format in ["email", "date-time", "uri", "regex"] {
        let schema = json!({"format": format});
        for value in [json!("("), json!("not one"), json!(1)] {
            assert_eq!(unmet(&schema, &value), [], "{schema} takes {value}");
            assert_eq!(
                unmet(&draft_7(&schema), &value),
                [],
                "Draft 7 {schema} takes {value}"
            );
        }
    }
}

/// `contentMediaType` and `contentEncoding` refuse no value, in either draft, whichever they
/// name.
///
/// Scenario: the two keywords name JSON and each of the five encodings that the package knows,
/// alone and together, in the 2020-12 draft and in Draft 7, and are given text that is neither.
///
/// Expected behavior:
/// - every value passes.
#[test]
fn the_content_keywords_refuse_no_value_in_either_draft() {
    let encodings = ["base64", "base64url", "base32", "base32hex", "base16"];
    let mut schemas = vec![json!({"contentMediaType": "application/json"})];
    for encoding in encodings {
        schemas.push(json!({"contentEncoding": encoding}));
        schemas.push(json!({"contentMediaType": "application/json", "contentEncoding": encoding}));
    }
    for schema in schemas {
        for value in [json!("{"), json!("!!"), json!("/w==")] {
            assert_eq!(unmet(&schema, &value), [], "{schema} takes {value}");
            assert_eq!(
                unmet(&draft_7(&schema), &value),
                [],
                "Draft 7 {schema} takes {value}"
            );
        }
    }
}

/// A schema written to Draft 7 takes the same values as the 2020-12 schema that it reads as.
///
/// Scenario: four pairs, each a 2020-12 schema and the Draft 7 schema that says the same:
/// `$defs` and `definitions`; `prefixItems` with `items`, and `items` as a list with
/// `additionalItems`; `dependentRequired` and `dependencies`; and a `$ref` beside a keyword,
/// which Draft 7 ignores, and the same `$ref` alone. Each is given values that pass and values
/// that do not.
///
/// Expected behavior:
/// - each value passes both schemas of its pair, or neither.
#[test]
fn a_schema_written_to_either_draft_takes_the_same_values() {
    let pairs = [
        (
            json!({"$defs": {"n": {"type": "integer"}}, "properties": {"a": {"$ref": "#/$defs/n"}}}),
            json!({"definitions": {"n": {"type": "integer"}}, "properties": {"a": {"$ref": "#/definitions/n"}}}),
        ),
        (
            json!({"prefixItems": [{"type": "string"}], "items": {"type": "integer"}}),
            json!({"items": [{"type": "string"}], "additionalItems": {"type": "integer"}}),
        ),
        (
            json!({"dependentRequired": {"a": ["b"]}}),
            json!({"dependencies": {"a": ["b"]}}),
        ),
        (
            json!({"$defs": {"n": {"type": "integer"}}, "$ref": "#/$defs/n"}),
            json!({"definitions": {"n": {"type": "integer"}}, "$ref": "#/definitions/n", "minimum": 5}),
        ),
    ];
    let values = [
        json!({"a": 1}),
        json!({"a": "1"}),
        json!({"a": 1, "b": 2}),
        json!(["a", 1, 2]),
        json!([1, "a"]),
        json!(["a", "b"]),
        json!(1),
        json!(7),
        json!("1"),
    ];
    for (later, earlier) in pairs {
        let earlier = draft_7(&earlier);
        for value in &values {
            let passes = |schema| unmet(schema, value).is_empty();
            assert_eq!(
                passes(&later),
                passes(&earlier),
                "{later} and {earlier} over {value}"
            );
        }
    }
}

/// A schema is read in the draft that its `$schema` names, in the 2020-12 draft where it names
/// none, and only in those two.
///
/// Scenario: `$schema` names the 2020-12 draft and Draft 7, each as written with and without
/// its closing `#` and over `https`, and names Draft 4, Draft 6, the 2019-09 draft and a schema
/// of no draft; a schema with no `$schema` holds `prefixItems`, which Draft 7 does not know.
///
/// Expected behavior:
/// - the 2020-12 draft and Draft 7 are read, however written;
/// - the other four are `Unread::Draft`, at `/$schema`;
/// - with no `$schema`, `prefixItems` refuses a list whose first item is no text.
#[test]
fn a_schema_is_read_in_the_two_drafts_and_no_other() {
    for uri in [
        "https://json-schema.org/draft/2020-12/schema",
        "https://json-schema.org/draft/2020-12/schema#",
        DRAFT_7,
        "http://json-schema.org/draft-07/schema",
        "https://json-schema.org/draft-07/schema#",
    ] {
        assert!(
            Validator::new(&json!({"$schema": uri})).is_ok(),
            "{uri} is read"
        );
    }
    for uri in [
        "http://json-schema.org/draft-04/schema#",
        "http://json-schema.org/draft-06/schema#",
        "https://json-schema.org/draft/2019-09/schema",
        "https://example.com/a-schema-of-no-draft",
    ] {
        let schema = json!({"$schema": uri});
        let unread = Some(Unread::Draft {
            at: crate::at("/$schema"),
        });
        assert_eq!(Validator::new(&schema).err(), unread, "{uri} is not read");
    }
    assert_eq!(
        unmet(&json!({"prefixItems": [{"type": "string"}]}), &json!([1])).len(),
        1
    );
}

/// A schema's draft is read from its root's `$schema`: Draft 7 where it names that one, the
/// 2020-12 draft where it names that one or none, and no draft where it names another.
///
/// Scenario: schemas name Draft 7, the 2020-12 draft, none, Draft 4 and the 2019-09 draft, and
/// one that names none holds Draft 7's `$schema` below its root.
///
/// Expected behavior:
/// - Draft 7, the 2020-12 draft twice, no draft twice, and the 2020-12 draft.
#[test]
fn a_schema_s_draft_is_read_from_its_root() {
    let rows = [
        (json!({"$schema": DRAFT_7}), Some(Draft::V7)),
        (
            json!({"$schema": "https://json-schema.org/draft/2020-12/schema"}),
            Some(Draft::V202012),
        ),
        (json!({"type": "integer"}), Some(Draft::V202012)),
        (
            json!({"$schema": "http://json-schema.org/draft-04/schema#"}),
            None,
        ),
        (
            json!({"$schema": "https://json-schema.org/draft/2019-09/schema"}),
            None,
        ),
        (
            json!({"properties": {"a": {"$schema": DRAFT_7}}}),
            Some(Draft::V202012),
        ),
    ];
    for (schema, read) in rows {
        assert_eq!(draft(&schema), read, "{schema}");
    }
}
