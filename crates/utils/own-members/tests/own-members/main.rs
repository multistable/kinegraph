// SPDX-License-Identifier: Apache-2.0
//! The tests of `kinegraph-own-members`: each case of a `oneOf` given `false` for a member that another case states and it does not, and every other part of a schema left as it is. Each compares the whole schema with the one expected, so that nothing else is seen to change.

use kinegraph_own_members::own_members_only;
use schemars::Schema;
use serde_json::{Value, json};

/// Returns `schema` after [`own_members_only`], or none where it is no schema.
fn owned(schema: &Value) -> Option<Value> {
    let mut schema = Schema::try_from(schema.clone()).ok()?;
    own_members_only(&mut schema);
    Some(schema.to_value())
}

/// Each case of a `oneOf` refuses a member that another case states and it does not, and keeps its own.
///
/// Scenario: a `oneOf` of two cases, the first stating `a`, a text, and the second `b`, a number.
///
/// Expected behavior:
/// - the first gains `b` with the schema `false` and keeps `a` as it was;
/// - the second gains `a` with the schema `false` and keeps `b` as it was;
/// - nothing else of the schema changes.
#[test]
fn each_case_refuses_a_member_that_another_case_states_and_it_does_not() {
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

/// A case that has nothing to refuse is left as it is: it gains no `properties`.
///
/// Scenario: a `oneOf` of two cases that are each a `const`, as a set of words is written; and a `oneOf` of one case, an object with no `properties`.
///
/// Expected behavior:
/// - no case states a member, so no case has one to refuse;
/// - each schema is the same after as before.
#[test]
fn a_case_with_nothing_to_refuse_is_left_as_it_is() {
    let schemas = [
        json!({"oneOf": [{"const": "a"}, {"const": "b"}]}),
        json!({"oneOf": [{"type": "object"}]}),
    ];

    for schema in schemas {
        assert_eq!(owned(&schema), Some(schema));
    }
}

/// Of three cases, a member that two of them state is refused by the third and left in the two.
///
/// Scenario: a `oneOf` of three cases: the first two state `shared`, each with a schema of its own, and the third states `c` alone.
///
/// Expected behavior:
/// - the third gains `shared` with the schema `false`, once, and keeps `c`;
/// - the first two keep `shared` as each stated it, and each gains `c` with the schema `false`;
/// - nothing else of the schema changes.
#[test]
fn a_member_that_two_of_three_cases_state_is_refused_by_the_third() {
    let schema = json!({"oneOf": [
        {"properties": {"shared": {"const": 1}}},
        {"properties": {"shared": {"const": 2}}},
        {"properties": {"c": {}}}
    ]});

    assert_eq!(
        owned(&schema),
        Some(json!({"oneOf": [
            {"properties": {"shared": {"const": 1}, "c": false}},
            {"properties": {"shared": {"const": 2}, "c": false}},
            {"properties": {"c": {}, "shared": false}}
        ]}))
    );
}

/// The transform applied twice gives what it gives once: a member given `false` is a member that its case states, and it is not given again.
///
/// Scenario: a `oneOf` of three cases, two of which share a member, each with one member of its own, owned once and then owned again.
///
/// Expected behavior:
/// - owned once, each case refuses the members that it does not state, so that what is compared is there;
/// - the schema owned twice is the schema owned once.
#[test]
fn applied_twice_it_gives_what_once_gives() {
    let schema = json!({"oneOf": [
        {"properties": {"shared": {}, "a": {}}},
        {"properties": {"shared": {}, "b": {}}},
        {"properties": {"c": {}}}
    ]});
    let once = owned(&schema);

    assert_eq!(
        once,
        Some(json!({"oneOf": [
            {"properties": {"shared": {}, "a": {}, "b": false, "c": false}},
            {"properties": {"shared": {}, "b": {}, "a": false, "c": false}},
            {"properties": {"c": {}, "shared": false, "a": false, "b": false}}
        ]}))
    );
    assert_eq!(once.as_ref().and_then(owned), once);
}
