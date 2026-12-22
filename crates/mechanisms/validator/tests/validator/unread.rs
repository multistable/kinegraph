// SPDX-License-Identifier: Apache-2.0
//! Schemas that are not read: a reference that does not resolve inside the schema, a pattern
//! that the `regex` crate does not read, a schema that its draft's own schema refuses, and a
//! `$schema` or an `$id` below the root; and the references that resolve.

use found::Found;
use kinegraph_validator::{Unmet, Unread, Validator};
use serde_json::{Value, json};

use crate::unmet;

/// Returns why `schema` is not read, or none where it is.
fn unread(schema: &Value) -> Option<Unread> {
    Validator::new(schema).err()
}

/// A `$ref` or a `$dynamicRef` that does not resolve inside the schema is unread, and nothing is
/// fetched.
///
/// Scenario: a `$ref` to a document over `https`, over `http`, as a file that is not there and
/// as a schema in a file that is, by a relative name and under a base that `$id` gives; a `$ref`
/// to a pointer and to an anchor that the schema does not hold, in either draft; a `$ref` whose
/// percent-encoding no URI writes, one whose pointer is percent-encoded as no UTF-8, one that
/// indexes a list by a word, and one that is no URI reference; and a `$dynamicRef` to an anchor
/// that it does not hold.
///
/// Expected behavior:
/// - each is `Unread::Reference`, the schema in a file that is there among them, since nothing
///   is read from a file.
#[test]
fn a_reference_that_does_not_resolve_inside_the_schema_is_unread() {
    let draft_7 = "http://json-schema.org/draft-07/schema#";
    let file = format!(
        "file://{}/tests/validator/referenced.json",
        env!("CARGO_MANIFEST_DIR")
    );
    for schema in [
        json!({"$ref": "https://example.com/a.json"}),
        json!({"$ref": "http://example.com/a.json"}),
        json!({"$ref": "file:///a.json"}),
        json!({"$ref": file}),
        json!({"$ref": "#/$defs/a%zz", "$defs": {"a": {}}}),
        json!({"$ref": "#/$defs/%FF", "$defs": {"a": {}}}),
        json!({"$ref": "#/allOf/x", "allOf": [{}]}),
        json!({"$ref": "http://[bad"}),
        json!({"$ref": "a.json"}),
        json!({"$id": "https://example.com/root.json", "$ref": "a.json"}),
        json!({"properties": {"a": {"$ref": "#/$defs/missing"}}}),
        json!({"properties": {"a": {"$ref": "#missing"}}}),
        json!({"$schema": draft_7, "properties": {"a": {"$ref": "#/definitions/missing"}}}),
        json!({"properties": {"a": {"$dynamicRef": "#missing"}}}),
    ] {
        assert_eq!(unread(&schema), Some(Unread::Reference), "{schema}");
    }
}

/// A reference into the schema resolves, by a pointer, by an anchor and back to the root.
///
/// Scenario: a `$ref` into `$defs`, one to an `$anchor`, one to `#` that names the root, and a
/// `$ref` into `$defs` under a base that `$id` gives, each refusing a value of the wrong type.
///
/// Expected behavior:
/// - each schema is read;
/// - each refuses the value where the reference leads.
#[test]
fn a_reference_into_the_schema_resolves() {
    for (schema, value) in [
        (
            json!({"$defs": {"n": {"type": "integer"}}, "$ref": "#/$defs/n"}),
            json!("1"),
        ),
        (
            json!({"$defs": {"n": {"$anchor": "n", "type": "integer"}}, "$ref": "#n"}),
            json!("1"),
        ),
        (json!({"type": "array", "items": {"$ref": "#"}}), json!([1])),
        (
            json!({"$id": "https://example.com/root.json", "$defs": {"n": {"type": "integer"}}, "$ref": "#/$defs/n"}),
            json!("1"),
        ),
    ] {
        assert_eq!(unmet(&schema, &value).len(), 1, "{schema} refuses {value}");
    }
}

/// A pattern that the `regex` crate does not build is unread, at the pattern, in either draft:
/// one that it does not read, and one too large for it, since a schema's pattern has no bound of
/// its own.
///
/// Scenario: a `pattern` with a look-ahead, one with a back-reference, one that is not closed
/// and one too large for the crate to build, in the 2020-12 draft and in Draft 7; and a key of
/// `patternProperties` with a look-ahead.
///
/// Expected behavior:
/// - each is `Unread::Pattern`, at the pointer to the `pattern` or to the key.
#[test]
fn a_pattern_that_the_regex_crate_does_not_read_is_unread() {
    let draft_7 = "http://json-schema.org/draft-07/schema#";
    let at = |at: &str| Some(Unread::Pattern { at: crate::at(at) });
    for pattern in ["(?=a)", "(a)\\1", "(", "a{1000}{1000}"] {
        let schema = json!({"properties": {"a": {"pattern": pattern}}});
        assert_eq!(unread(&schema), at("/properties/a/pattern"), "{schema}");
        let schema = json!({"$schema": draft_7, "properties": {"a": {"pattern": pattern}}});
        assert_eq!(unread(&schema), at("/properties/a/pattern"), "{schema}");
    }
    let keyed = json!({"patternProperties": {"(?=a)": {}}});
    assert_eq!(unread(&keyed), at("/patternProperties/(?=a)"));
}

/// A pattern that the package does not compile, since no value can meet it, leaves the schema
/// read, and one where a value can meet it does not.
///
/// Scenario: a pattern with a look-ahead in `$defs` that no `$ref` names, in an `if` with
/// neither `then` nor `else`, and in a `not`.
///
/// Expected behavior:
/// - the first two schemas are read;
/// - the third is `Unread::Pattern`, at `/not/pattern`.
#[test]
fn a_pattern_that_nothing_compiles_leaves_the_schema_read() {
    assert_eq!(unread(&json!({"$defs": {"x": {"pattern": "(?=a)"}}})), None);
    assert_eq!(unread(&json!({"if": {"pattern": "(?=a)"}})), None);
    assert_eq!(
        unread(&json!({"not": {"pattern": "(?=a)"}})),
        Some(Unread::Pattern {
            at: crate::at("/not/pattern")
        })
    );
}

/// A pattern is read as the `regex` crate reads one, and not as ECMA-262 does.
///
/// Scenario: `\d` is given a digit of another script; a group that the crate names as
/// `(?P<name>…)` and the end of text as `\z` are read.
///
/// Expected behavior:
/// - `\d` matches the digit, as the crate's Unicode classes do;
/// - the two patterns that ECMA-262 does not write are read, and match.
#[test]
fn a_pattern_is_read_as_the_regex_crate_reads_one() {
    assert_eq!(unmet(&json!({"pattern": "^\\d$"}), &json!("\u{663}")), []);
    assert_eq!(
        unmet(&json!({"pattern": "^(?P<first>a)b\\z"}), &json!("ab")),
        []
    );
}

/// A schema that its draft's own schema refuses is unread, at the pointer to what it refuses.
///
/// Scenario: a `type` that is a number, one that names no type, a `minimum` that is text, a
/// `$schema` that is no text, a root `$id` with a fragment, which the 2020-12 draft's own schema
/// refuses, and, in Draft 7, a `contentMediaType` that is a number and a `required` that names
/// one key twice.
///
/// Expected behavior:
/// - each is `Unread::Schema`, at the pointer to the keyword that is wrong.
#[test]
fn a_schema_that_its_draft_refuses_is_unread() {
    let draft_7 = "http://json-schema.org/draft-07/schema#";
    for (schema, at) in [
        (json!({"type": 5}), "/type"),
        (
            json!({"properties": {"a": {"type": "text"}}}),
            "/properties/a/type",
        ),
        (json!({"minimum": "1"}), "/minimum"),
        (json!({"$schema": 5}), "/$schema"),
        (json!({"$id": "https://shop.test/c.json#frag"}), "/$id"),
        (
            json!({"$schema": draft_7, "required": ["a", "a"]}),
            "/required",
        ),
        (
            json!({"$schema": draft_7, "contentMediaType": 5}),
            "/contentMediaType",
        ),
    ] {
        assert_eq!(
            unread(&schema),
            Some(Unread::Schema { at: crate::at(at) }),
            "{schema}"
        );
    }
}

/// A root's `$id` that is no URI reference is unread as such, in either draft, before its
/// draft's own schema is asked.
///
/// Scenario: a root `$id` of `a b c`, of `http://[bad` and of 5, each in the 2020-12 draft and in
/// Draft 7.
///
/// Expected behavior:
/// - each is `Unread::Id`, at `/$id`.
#[test]
fn a_root_id_that_is_no_uri_reference_is_unread() {
    let draft_7 = "http://json-schema.org/draft-07/schema#";
    for id in [json!("a b c"), json!("http://[bad"), json!(5)] {
        for schema in [json!({"$id": id}), json!({"$schema": draft_7, "$id": id})] {
            let at = crate::at("/$id");
            assert_eq!(unread(&schema), Some(Unread::Id { at }), "{schema}");
        }
    }
}

/// Only the root states `$schema` and `$id`: below it, either is unread at its pointer, and a key
/// or a value that is no subschema states neither.
///
/// Scenario: a subschema below the root states `$schema`, naming Draft 4 or the root's own
/// draft, or states `$id`, in either draft and three subschemas deep, or states both; a key of
/// `properties` is named `$id` and `$schema`; `const` holds an object with `$id`; in Draft 7, a
/// subschema's `$id` is an anchor, `#foo`, or stands beside a `$ref`, which Draft 7 reads alone;
/// and the root states both.
///
/// Expected behavior:
/// - a `$schema` below the root is `Unread::Draft`, and an `$id` below it `Unread::Embedded`,
///   each at the pointer to it, and a subschema that states both is `Unread::Draft`;
/// - the keys of `properties`, the value of `const`, Draft 7's anchor and its `$id` beside a
///   `$ref`, and the root's own are read.
#[test]
fn only_the_root_states_its_draft_and_its_id() {
    let draft_7 = "http://json-schema.org/draft-07/schema#";
    let draft = |at: &str| Some(Unread::Draft { at: crate::at(at) });
    let embedded = |at: &str| Some(Unread::Embedded { at: crate::at(at) });
    for (schema, expected) in [
        (
            json!({"properties": {"a": {"$schema": "http://json-schema.org/draft-04/schema#"}}}),
            draft("/properties/a/$schema"),
        ),
        (
            json!({"items": {"$schema": "https://json-schema.org/draft/2020-12/schema"}}),
            draft("/items/$schema"),
        ),
        (
            json!({"$defs": {"u": {"$id": "https://example.com/u", "type": "object"}}}),
            embedded("/$defs/u/$id"),
        ),
        (
            json!({"allOf": [{}, {"$id": "u.json"}]}),
            embedded("/allOf/1/$id"),
        ),
        (
            json!({"properties": {"a": {"items": {"not": {"$id": "u.json"}}}}}),
            embedded("/properties/a/items/not/$id"),
        ),
        (
            json!({"$schema": draft_7, "definitions": {"u": {"$id": "u.json"}}}),
            embedded("/definitions/u/$id"),
        ),
        (
            json!({"properties": {"$id": {"type": "string"}, "$schema": {}}}),
            None,
        ),
        (json!({"const": {"$id": "u.json", "$schema": 5}}), None),
        (
            json!({"$defs": {"a": {"$id": "x.json", "$schema": draft_7}}}),
            draft("/$defs/a/$schema"),
        ),
        (
            json!({"$schema": draft_7, "definitions": {"a": {"$id": "#foo"}}}),
            None,
        ),
        (
            json!({"$schema": draft_7, "definitions": {"a": {"$id": "https://example.com/x", "$ref": "#/definitions/b"}, "b": {}}}),
            None,
        ),
        (
            json!({"$schema": draft_7, "$id": "https://example.com/root.json"}),
            None,
        ),
    ] {
        assert_eq!(unread(&schema), expected, "{schema}");
    }
}

/// A `$ref` to a draft's own schema resolves, since the package holds it, and what a value does
/// not meet of it stands in that schema, even where this schema holds a keyword at the same
/// pointer.
///
/// Scenario: a schema that is a `$ref` to the 2020-12 draft's own schema, and whose
/// `properties` take an integer for `type`, is given a schema whose `type` is the number 5.
///
/// Expected behavior:
/// - the schema is read;
/// - the value does not meet the draft's `anyOf` at `/type`, at the pointer to it in the
///   draft's own schema, `/properties/type/anyOf`, and `expected` is `None`, since that keyword
///   is not in this schema.
#[test]
fn a_reference_to_a_draft_s_own_schema_resolves_into_that_schema() {
    let schema = json!({
        "$ref": "https://json-schema.org/draft/2020-12/schema",
        "properties": {"type": {"anyOf": [{"type": "integer"}]}}
    });
    let one = Unmet {
        at: crate::at("/type"),
        keyword: "anyOf".to_owned(),
        keyword_at: crate::at("/properties/type/anyOf"),
        expected: None,
        found: Found::Number,
        of_a_key: false,
    };
    assert_eq!(unmet(&schema, &json!({"type": 5})), [one]);
}
