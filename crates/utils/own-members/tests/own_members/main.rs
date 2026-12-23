// SPDX-License-Identifier: Apache-2.0
//! The tests of `kinegraph-own-members`: each case of a `oneOf` given `false` for a member that only another case states, and every other part of a schema left as it is. Each compares the whole schema with the one expected, so that nothing else is seen to change.

use kinegraph_own_members::own_members_only;
use schemars::Schema;
use serde_json::{Value, json};

/// Returns `schema` after [`own_members_only`], or none where it is no schema.
fn owned(schema: &Value) -> Option<Value> {
    let mut schema = Schema::try_from(schema.clone()).ok()?;
    own_members_only(&mut schema);
    Some(schema.to_value())
}

/// Each case of a `oneOf` refuses a member that only another case states, and keeps its own.
///
/// Scenario: a `oneOf` of two cases, the first stating `a`, a text, and the second `b`, a number.
///
/// Expected behavior:
/// - the first gains `b` with the schema `false` and keeps `a` as it was;
/// - the second gains `a` with the schema `false` and keeps `b` as it was;
/// - nothing else of the schema changes.
#[test]
fn each_case_refuses_a_member_that_only_another_case_states() {
    let schema = json!({"oneOf": [
        {"type": "object", "properties": {"a": {"type": "string"}}, "required": ["a"]},
        {"type": "object", "properties": {"b": {"type": "number"}}}
    ]});

    assert_eq!(
        owned(&schema),
        Some(json!({"oneOf": [
            {"type": "object", "properties": {"a": {"type": "string"}, "b": false}, "required": ["a"]},
            {"type": "object", "properties": {"b": {"type": "number"}, "a": false}}
        ]}))
    );
}

/// A member that both cases state is left as each states it.
///
/// Scenario: a `oneOf` of two cases that both state `kind`, each with a schema of its own, and each one member of its own besides.
///
/// Expected behavior:
/// - each keeps `kind` as it stated it;
/// - each gains the other's own member with the schema `false`, and nothing else.
#[test]
fn a_member_that_both_cases_state_is_left() {
    let schema = json!({"oneOf": [
        {"properties": {"kind": {"const": "one"}, "a": {}}},
        {"properties": {"kind": {"const": "two"}, "b": {}}}
    ]});

    assert_eq!(
        owned(&schema),
        Some(json!({"oneOf": [
            {"properties": {"kind": {"const": "one"}, "a": {}, "b": false}},
            {"properties": {"kind": {"const": "two"}, "b": {}, "a": false}}
        ]}))
    );
}

/// A schema with no list of cases is left as it is.
///
/// Scenario: a schema of an object with members and no `oneOf`; a schema whose `oneOf` is an object and not a list; and a schema whose `anyOf` lists two cases of different members.
///
/// Expected behavior:
/// - each is the same schema after as before.
#[test]
fn a_schema_with_no_list_of_cases_is_left_as_it_is() {
    let schemas = [
        json!({"type": "object", "properties": {"a": {"type": "string"}}}),
        json!({"oneOf": {"properties": {"a": {}}}}),
        json!({"anyOf": [{"properties": {"a": {}}}, {"properties": {"b": {}}}]}),
    ];

    for schema in schemas {
        assert_eq!(owned(&schema), Some(schema));
    }
}

/// A case with no `properties` gains them, with `false` for each member that another case states; a case that is no object is left.
///
/// Scenario: a `oneOf` of three cases: one stating `a`, one with a type and no `properties`, and `true`.
///
/// Expected behavior:
/// - the first is left as it was: no other case states a member;
/// - the second gains `properties` holding `a` with the schema `false`;
/// - `true` is left.
#[test]
fn a_case_with_no_properties_gains_them_and_one_that_is_no_object_is_left() {
    let schema = json!({"oneOf": [
        {"properties": {"a": {"type": "string"}}},
        {"type": "object"},
        true
    ]});

    assert_eq!(
        owned(&schema),
        Some(json!({"oneOf": [
            {"properties": {"a": {"type": "string"}}},
            {"type": "object", "properties": {"a": false}},
            true
        ]}))
    );
}

/// The transform applied twice gives what it gives once: a member given `false` is a member that its case states, and it is not given again.
///
/// Scenario: a `oneOf` of three cases, two of which share a member, each with one member of its own, owned once and then owned again.
///
/// Expected behavior:
/// - the schema owned twice is the schema owned once.
#[test]
fn applied_twice_it_gives_what_once_gives() {
    let schema = json!({"oneOf": [
        {"properties": {"shared": {}, "a": {}}},
        {"properties": {"shared": {}, "b": {}}},
        {"properties": {"c": {}}}
    ]});
    let once = owned(&schema);

    assert_eq!(once.as_ref().and_then(owned), once);
}
