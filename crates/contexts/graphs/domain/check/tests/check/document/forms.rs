// SPDX-License-Identifier: Apache-2.0
//! The forms of what a graph is made of (document §7, 1): the document, its name, its input's
//! schema, its nodes and edges as lists of objects, a node's id, kind, join and failure, its
//! configuration as an object, an edge's ends and port, and a switch's cases and their ports.

use graphs::Rule;
use serde_json::{Value, json};

use crate::document::{Found, changed, checked, document, found, refused, refused_with};

/// The finding of a name that is not one.
const NOT_A_NAME: &str = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";

/// The finding of a field that holds a list, where it holds another value.
const NOT_A_LIST: &str = "This field holds a list, and this value is not one.";

/// Returns whether `refused` holds a finding at `at` of `rule` with `message`.
fn holds(refused: &[Found], at: &str, rule: Rule, message: &str) -> bool {
    refused.contains(&found(at, rule, message))
}

/// A document that is no object is refused, and one with no name, or a name not of a
/// workflow's form, is refused at the document or at its name.
///
/// Scenario: a list is checked; the document's name is removed; and it is written, in turn,
/// with a capital, with two hyphens together, with a hyphen first, empty, and as a number.
///
/// Expected behavior:
/// - the list: one finding at the root;
/// - no name: one finding at the root, which names `name`;
/// - each other name: one finding at the name.
#[test]
fn a_document_and_its_name_are_refused_where_not_of_their_form() {
    let message = "A document is an object, and this value is not one.";
    assert_eq!(refused(&json!([])), [found("", Rule::WrongForm, message)]);
    let message = "A document states \"name\", and this one does not.";
    assert_eq!(
        refused_with("/name", None),
        [found("", Rule::FieldNotStated, message)]
    );
    let message = "This is not a workflow's name, which is groups of lower-case letters and \
                   digits joined by single hyphens, 63 characters at most.";
    for name in [
        json!("Refunds"),
        json!("re--funds"),
        json!("-refunds"),
        json!(""),
        json!(1),
    ] {
        assert_eq!(
            refused_with("/name", Some(name)),
            [found("/name", Rule::NotAName, message)]
        );
    }
}

/// A workflow's name holds 63 characters at most, and one past them is refused at it.
///
/// Scenario: the document's name is written as 63 letters, and as 64.
///
/// Expected behavior:
/// - the first is a graph, which gives the name;
/// - the second has one finding, at the name.
#[test]
fn a_workflow_s_name_is_refused_one_character_past_its_bound() {
    let named = |letters: usize| changed(document(), "/name", Some(json!("w".repeat(letters))));
    let graph = checked(&named(63)).unwrap();
    assert_eq!(graph.name().as_str(), "w".repeat(63));
    let message = "This is not a workflow's name, which is groups of lower-case letters and \
                   digits joined by single hyphens, 63 characters at most.";
    assert_eq!(
        refused(&named(64)),
        [found("/name", Rule::NotAName, message)]
    );
}

/// A name in a document holds 63 characters at most, and one past them is refused wherever the
/// document writes it.
///
/// Scenario: the transform's id `amount`, the port `large` of the switch's case and its default
/// port `small` are each written as 63 letters, and as 64, at each place that names it: the id
/// at the node, at the edge that enters it, at the edge that leaves it and in the switch's
/// guard; and each port at the switch and at the edge that leaves it.
///
/// Expected behavior:
/// - each of 63 is a graph;
/// - each of 64 has a finding at each of those places but the guard, whose read is not judged
///   while a node's id is unread, and no other.
#[test]
fn a_name_in_a_document_is_refused_one_character_past_its_bound() {
    for (name, places) in [
        (
            "amount",
            &["/nodes/1/id", "/edges/0/to", "/edges/1/from"][..],
        ),
        ("large", &["/nodes/2/with/cases/0/port", "/edges/2/port"]),
        ("small", &["/nodes/2/with/default_port", "/edges/3/port"]),
    ] {
        let renamed = |letters: usize| -> Value {
            let written = document().to_string();
            serde_json::from_str(&written.replace(name, &"n".repeat(letters))).unwrap()
        };
        assert!(checked(&renamed(63)).is_ok(), "{name}");
        let expected: Vec<Found> = (places.iter())
            .map(|at| found(at, Rule::NotAName, NOT_A_NAME))
            .collect();
        assert_eq!(refused(&renamed(64)), expected, "{name}");
    }
}

/// The input's schema is an object, as the document writes it.
///
/// Scenario: `input_schema` is written as `true`.
///
/// Expected behavior:
/// - one finding, at it.
#[test]
fn an_input_schema_that_is_no_object_is_refused() {
    let message = "This field holds a schema, which is an object, and this value is not one.";
    let refused = refused_with("/input_schema", Some(json!(true)));
    assert_eq!(refused, [found("/input_schema", Rule::WrongForm, message)]);
}

/// The document's `input_schema`, a trigger's `event_schema` and a transform's `value_schema`
/// are each read by the validator, once, as a kind's `config` is, and what it does not read is
/// refused in the sentence of `config`'s, naming the schema; a schema in which a finding
/// already stands is not read.
///
/// Scenario: `input_schema`, the start's `event_schema`, and then the first transform's
/// `value_schema`, gives a property `a` a pattern that looks ahead, a `type` of 5, a `$ref` that
/// leads nowhere, or one that names another document; or names Draft 4 in its `$schema`; then,
/// in documents that are taken, each gives `a` a `$ref` into its own `$defs`. Then
/// `event_schema` and `value_schema`, which are judged as literals, give `a` a pattern written
/// as an expression.
///
/// Expected behavior:
/// - each is refused with one finding, at the keyword, or at the schema where the validator
///   does not say where the reference stands;
/// - a `$ref` into the schema's own `$defs` is taken;
/// - the pattern written as an expression is the one finding, at the pattern, which says that a
///   schema holds no expression: the schema is not read.
#[test]
fn a_document_s_schema_that_the_validator_does_not_read_is_refused() {
    let pattern = "A pattern is a regular expression that Rust's \"regex\" crate builds, which \
                   has no look-around and no back-reference and is within the size that the crate \
                   builds, and the crate does not build this one.";
    let four = "This build reads a schema in the 2020-12 draft or in Draft 7, and this \
                \"$schema\" names another.";
    for (at, field) in [
        ("/input_schema", "\"input_schema\""),
        ("/nodes/0/with/event_schema", "\"event_schema\""),
        ("/nodes/1/with/value_schema", "\"value_schema\""),
    ] {
        let a = format!("{at}/properties/a");
        let with_a = |schema| json!({"type": "object", "properties": {"a": schema}});
        let given = |schema| {
            let configured = changed(document(), "/nodes/0/with", Some(json!({})));
            changed(configured, at, Some(schema))
        };
        let refused = |schema| super::refused(&given(with_a(schema)));
        let ahead = json!({"type": "string", "pattern": "(?=a)"});
        assert_eq!(
            refused(ahead),
            [found(&format!("{a}/pattern"), Rule::SchemaUnread, pattern)]
        );
        let draft = format!(
            "{field} is a schema of its draft, and the draft's own schema refuses it here."
        );
        assert_eq!(
            refused(json!({"type": 5})),
            [found(&format!("{a}/type"), Rule::SchemaUnread, &draft)]
        );
        let nowhere = format!(
            "A \"$ref\" or a \"$dynamicRef\" in {field} leads nowhere inside it, and nothing is \
             fetched."
        );
        assert_eq!(
            refused(json!({"$ref": "#/$defs/none"})),
            [found(at, Rule::SchemaUnread, &nowhere)]
        );
        let another = format!(
            "\"$ref\" leads to a position of {field} alone, and this one names another document."
        );
        let outside = json!({"$ref": "https://other.test/a.json"});
        assert_eq!(
            refused(outside),
            [found(&format!("{a}/$ref"), Rule::SchemaUnread, &another)]
        );
        let named = json!({"$schema": "http://json-schema.org/draft-04/schema#", "type": "object"});
        let refused = super::refused(&given(named));
        assert_eq!(
            refused,
            [found(&format!("{at}/$schema"), Rule::SchemaUnread, four)],
            "{at}"
        );
        let defined = given(with_a(json!({"$ref": "#/$defs/n"})));
        let defined = changed(
            defined,
            &format!("{at}/$defs"),
            Some(json!({"n": {"type": "integer"}})),
        );
        assert!(crate::document::checked(&defined).is_ok(), "{at}");
    }
    let literal = "A schema is a literal, which holds no expression at any position inside it, and \
                   this object is one.";
    for at in ["/nodes/0/with/event_schema", "/nodes/1/with/value_schema"] {
        let configured = changed(document(), "/nodes/0/with", Some(json!({})));
        let pattern = json!({"type": "object", "properties": {"a": {"pattern": {"$expr": "x"}}}});
        let refused = super::refused(&changed(configured, at, Some(pattern)));
        let place = format!("{at}/properties/a/pattern");
        assert_eq!(
            refused,
            [found(&place, Rule::ExpressionNotTaken, literal)],
            "{at}"
        );
    }
}

/// A document's nodes are a list of at least one, and its edges a list.
///
/// Scenario: the nodes are removed, written as an object, and emptied; the edges are written
/// as an object, and the message edges as a text.
///
/// Expected behavior:
/// - no nodes: one finding at the root, which names `nodes`;
/// - nodes or edges that are no list, and message edges that are none: a finding at each;
/// - no node: a finding at the list.
#[test]
fn nodes_and_edges_that_are_no_list_and_no_node_are_refused() {
    let message = "A document states \"nodes\", and this one does not.";
    assert_eq!(
        refused_with("/nodes", None),
        [found("", Rule::FieldNotStated, message)]
    );
    assert_eq!(
        refused_with("/nodes", Some(json!({}))),
        [found("/nodes", Rule::WrongForm, NOT_A_LIST)]
    );
    let message = "A document holds at least one node, and this list holds none.";
    assert!(holds(
        &refused_with("/nodes", Some(json!([]))),
        "/nodes",
        Rule::OutOfBounds,
        message
    ));
    assert_eq!(
        refused_with("/edges", Some(json!({}))),
        [found("/edges", Rule::WrongForm, NOT_A_LIST)]
    );
    let messages = refused_with("/messages", Some(json!("none")));
    assert_eq!(messages, [found("/messages", Rule::WrongForm, NOT_A_LIST)]);
}

/// A node is an object that states its id, a name, and its kind; what it leaves unread is
/// judged by nothing that reads it.
///
/// Scenario: the wait is written as a number; its id is removed, and then written with a
/// space; its kind is removed.
///
/// Expected behavior:
/// - each is refused at the node, or at the id;
/// - with no kind, that is the one finding.
#[test]
fn a_node_that_is_no_object_or_lacks_an_id_or_a_kind_is_refused() {
    let message = "A node is an object, and this value is not one.";
    assert!(holds(
        &refused_with("/nodes/3", Some(json!(3))),
        "/nodes/3",
        Rule::WrongForm,
        message
    ));
    let message = "A node states \"id\", and this one does not.";
    assert!(holds(
        &refused_with("/nodes/3/id", None),
        "/nodes/3",
        Rule::FieldNotStated,
        message
    ));
    let spaced = refused_with("/nodes/3/id", Some(json!("on hold")));
    assert!(
        holds(&spaced, "/nodes/3/id", Rule::NotAName, NOT_A_NAME),
        "{spaced:?}"
    );
    let message = "A node states \"kind\", and this one does not.";
    assert_eq!(
        refused_with("/nodes/3/kind", None),
        [found("/nodes/3", Rule::FieldNotStated, message)]
    );
}

/// A node's join is one of the six, and its `on_error` one of the two.
///
/// Scenario: the last transform's join is written `any`, and its `on_error` `ignore`.
///
/// Expected behavior:
/// - one finding at each, which lists the names that it takes.
#[test]
fn a_join_and_an_on_error_that_name_none_of_theirs_are_refused() {
    let document = changed(document(), "/nodes/4/join", Some(json!("any")));
    let document = changed(document, "/nodes/4/on_error", Some(json!("ignore")));
    let join = "\"join\" is one of all_success, none_failed_min_one_success, all_done, \
                any_success, any_failed, all_failed, and this value is none of them.";
    let on_error = "\"on_error\" is one of fail_run, continue, and this value is none of them.";
    let expected = [
        found("/nodes/4/join", Rule::NotOneOf, join),
        found("/nodes/4/on_error", Rule::NotOneOf, on_error),
    ];
    assert_eq!(refused(&document), expected);
}

/// A node's configuration is an object.
///
/// Scenario: the wait's configuration is written as a list.
///
/// Expected behavior:
/// - one finding, at it.
#[test]
fn a_configuration_that_is_no_object_is_refused() {
    let message = "The configuration of a wait is an object, and this value is not one.";
    let refused = refused_with("/nodes/3/with", Some(json!([86400])));
    assert_eq!(refused, [found("/nodes/3/with", Rule::WrongForm, message)]);
}

/// An edge is an object that states its two ends, each a name, and leaves by a port that is a
/// name.
///
/// Scenario: an edge is written as a text; another has no `from`, another no `to`, and
/// another a port with a space, and then an empty one.
///
/// Expected behavior:
/// - one finding each, at the edge or at its port.
#[test]
fn an_edge_that_is_no_object_or_lacks_an_end_or_whose_port_is_no_name_is_refused() {
    let message = "An edge is an object, and this value is not one.";
    assert_eq!(
        refused_with("/edges/4", Some(json!("hold"))),
        [found("/edges/4", Rule::WrongForm, message)]
    );
    let from = refused_with("/edges/4/from", None);
    let message = "An edge states \"from\", and this one does not.";
    assert_eq!(from, [found("/edges/4", Rule::FieldNotStated, message)]);
    let to = refused_with("/edges/4/to", None);
    let message = "An edge states \"to\", and this one does not.";
    assert_eq!(to, [found("/edges/4", Rule::FieldNotStated, message)]);
    for port in ["late main", ""] {
        let refused = refused_with("/edges/4/port", Some(json!(port)));
        assert_eq!(
            refused,
            [found("/edges/4/port", Rule::NotAName, NOT_A_NAME)]
        );
    }
}

/// A switch's cases are a list of objects, each of which states its port, a name.
///
/// Scenario: the cases are written as an object; they are left out, beside the default port;
/// the case is written as a text; its port is removed; its port is written with a space; and
/// the default port is written with a space.
///
/// Expected behavior:
/// - one finding at the cases, at the configuration, at the case, or at the port; the edges
///   that leave the switch are judged by no port, since its ports are unread, though its
///   default names one.
#[test]
fn a_switch_s_cases_that_are_no_list_of_cases_each_with_a_port_are_refused() {
    let at = "/nodes/2/with/cases";
    let message = "A switch's cases are a list, and this value is not one.";
    assert_eq!(
        refused_with(at, Some(json!({}))),
        [found(at, Rule::WrongForm, message)]
    );
    let message = "The configuration of a switch states \"cases\", and this one does not.";
    assert_eq!(
        refused_with(at, None),
        [found("/nodes/2/with", Rule::FieldNotStated, message)]
    );
    let message = "A case of a switch is an object, and this value is not one.";
    let case = refused_with("/nodes/2/with/cases/0", Some(json!("large")));
    assert_eq!(
        case,
        [found("/nodes/2/with/cases/0", Rule::WrongForm, message)]
    );
    let message = "A case of a switch states \"port\", and this one does not.";
    let port = refused_with("/nodes/2/with/cases/0/port", None);
    assert_eq!(
        port,
        [found(
            "/nodes/2/with/cases/0",
            Rule::FieldNotStated,
            message
        )]
    );
    let spaced = refused_with("/nodes/2/with/cases/0/port", Some(json!("very large")));
    assert_eq!(
        spaced,
        [found(
            "/nodes/2/with/cases/0/port",
            Rule::NotAName,
            NOT_A_NAME
        )]
    );
    let default = refused_with("/nodes/2/with/default_port", Some(json!("very small")));
    assert_eq!(
        default,
        [found(
            "/nodes/2/with/default_port",
            Rule::NotAName,
            NOT_A_NAME
        )]
    );
}
