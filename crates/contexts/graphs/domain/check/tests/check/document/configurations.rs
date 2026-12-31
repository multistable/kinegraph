// SPDX-License-Identifier: Apache-2.0
//! What a transform, a switch, a wait and a start take under `with` (kinds §2, §4, §7, §9): a
//! transform's value, each schema as an object, a switch's mode and each case's guard, and a wait's
//! one field and the length of time that it may last; a wait's `until` is refused with a finding
//! that says that this build does not check it.

use graphs::Rule;
use kinegraph_check::Shape;
use serde_json::json;

use crate::document::{
    NO_EXPRESSION, changed, checked, document, form, found, judges_as, refused_with,
};

/// The finding of a schema that is not an object.
const NOT_A_SCHEMA: &str =
    "This field holds a schema, which is an object, and this value is not one.";

/// A transform states its value, and a schema that a transform or a start states is an object.
///
/// Scenario: the first transform's value is removed; its `value_schema` is a text; the start is
/// given a configuration whose `event_schema` is a list; and, in a document that is taken, the
/// start states an `event_schema` that is an object, and an `input_mapping`.
///
/// Expected behavior:
/// - no value: one finding at the configuration, which names `value`;
/// - each schema: one finding, at it;
/// - the start's two fields are taken: its event is judged as the schema written judges it,
///   and its input mapping is by its form, an expression.
#[test]
fn a_transform_states_its_value_and_each_schema_is_an_object() {
    let message = "The configuration of a transform states \"value\", and this one does not.";
    let refused = refused_with("/nodes/1/with/value", None);
    assert_eq!(
        refused,
        [found("/nodes/1/with", Rule::FieldNotStated, message)]
    );
    let at = "/nodes/1/with/value_schema";
    assert_eq!(
        refused_with(at, Some(json!("number"))),
        [found(at, Rule::WrongForm, NOT_A_SCHEMA)]
    );
    let start = refused_with("/nodes/0/with", Some(json!({"event_schema": []})));
    assert_eq!(
        start,
        [found(
            "/nodes/0/with/event_schema",
            Rule::WrongForm,
            NOT_A_SCHEMA
        )]
    );
    let with = json!({"event_schema": {"type": "object"}, "input_mapping": {"$expr": "event"}});
    let start = checked(&changed(document(), "/nodes/0/with", Some(with.clone()))).unwrap();
    let Shape::Trigger(trigger) = start.nodes()[0].shape() else {
        panic!("the start is no trigger");
    };
    let event = trigger.event_validator().unwrap();
    judges_as(event, "", &with["event_schema"], &[json!({}), json!(1)]);
    let mapping = trigger.input_mapping().map(form);
    assert_eq!(mapping, Some(json!({"expression": "event"})));
}

/// A switch's mode is `first_match` or `all_matches`, and each case states its guard.
///
/// Scenario: the switch's mode is `any`; and, in another document, its case's guard is
/// removed.
///
/// Expected behavior:
/// - one finding at the mode, which lists the two;
/// - one at the case, which names `when`.
#[test]
fn a_switch_s_mode_is_one_of_two_and_each_case_states_its_guard() {
    let message = "\"mode\" is one of first_match, all_matches, and this value is none of them.";
    let mode = refused_with("/nodes/2/with/mode", Some(json!("any")));
    assert_eq!(mode, [found("/nodes/2/with/mode", Rule::NotOneOf, message)]);
    let message = "A case of a switch states \"when\", and this one does not.";
    let guard = refused_with("/nodes/2/with/cases/0/when", None);
    assert_eq!(
        guard,
        [found(
            "/nodes/2/with/cases/0",
            Rule::FieldNotStated,
            message
        )]
    );
}

/// A wait states one of its two fields, and a literal length of time is a whole number of
/// seconds from 1 to 2,592,000; one worked out by an expression is taken, parsed.
///
/// Scenario: the wait is given both fields, then neither; its length is 0, 2,592,001, 1.5, a
/// text, and an object whose `$expr` is a number; and, in documents that are taken, 1,
/// 2,592,000 and an expression.
///
/// Expected behavior:
/// - both and neither: one finding at the configuration;
/// - each refused length: one finding at it; the object's says what an expression is;
/// - each other is a graph.
#[test]
fn a_wait_states_one_field_and_lasts_from_1_second_to_30_days() {
    let both = json!({"duration_seconds": 5, "until": "2027-01-01T00:00:00Z"});
    let message = "A wait states one of \"duration_seconds\" and \"until\", and this one states \
                   both.";
    let refused = refused_with("/nodes/3/with", Some(both));
    assert!(
        refused.contains(&found("/nodes/3/with", Rule::BothStated, message)),
        "{refused:?}"
    );
    let message = "A wait states one of \"duration_seconds\" and \"until\", and this one states \
                   neither.";
    let neither = refused_with("/nodes/3/with", Some(json!({})));
    assert_eq!(
        neither,
        [found("/nodes/3/with", Rule::FieldNotStated, message)]
    );
    let at = "/nodes/3/with/duration_seconds";
    let message = "A wait lasts a whole number of seconds from 1 to 2,592,000, and this value is \
                   not one.";
    for (seconds, rule) in [
        (json!(0), Rule::OutOfBounds),
        (json!(2_592_001), Rule::OutOfBounds),
        (json!(1.5), Rule::WrongForm),
        (json!("60"), Rule::WrongForm),
    ] {
        assert_eq!(refused_with(at, Some(seconds)), [found(at, rule, message)]);
    }
    let object = refused_with(at, Some(json!({"$expr": 60})));
    assert_eq!(object, [found(at, Rule::WrongForm, NO_EXPRESSION)]);
    for seconds in [
        json!(1),
        json!(2_592_000),
        json!({"$expr": "input.seconds"}),
    ] {
        assert!(checked(&changed(document(), at, Some(seconds))).is_ok());
    }
}

/// A wait's `until` is refused with a finding that says that this build does not check it.
///
/// Scenario: the wait states `until` in place of its length.
///
/// Expected behavior:
/// - one finding, at `until`.
#[test]
fn a_wait_s_until_is_refused_as_not_checked() {
    let until = json!({"until": "2027-01-01T00:00:00Z"});
    let refused = refused_with("/nodes/3/with", Some(until));
    let message = "This build does not check \"until\".";
    assert_eq!(
        refused,
        [found("/nodes/3/with/until", Rule::NotChecked, message)]
    );
}
