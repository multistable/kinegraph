// SPDX-License-Identifier: Apache-2.0
//! The kinds that a node may name: `name@version` in its form, a kind that kinegraph carries,
//! and of those the four that this build checks; any other is refused with a finding that says
//! that this build does not check it, as a list that holds a message edge is.

use graphs::Rule;
use serde_json::json;

use crate::document::{checked, document, found, refused_with};

/// A kind that is not written `name@version` in its form is refused where it is written.
///
/// Scenario: the wait's kind is written with no version, with a namespace that opens with a
/// digit, with one that holds a capital, with a name of 129 characters, with a version of 65, with a character that no kind
/// writes, and as a number.
///
/// Expected behavior:
/// - one finding each, at the kind, which gives the form.
#[test]
fn a_kind_not_written_in_its_form_is_refused() {
    let message = "This is not a kind and its version, written `name@version` in letters, \
                   digits, `_`, `.` and `-`.";
    let long_name = format!("{}@1", "w".repeat(129));
    let long_version = format!("wait@{}", "1".repeat(65));
    let written = [
        json!("wait"),
        json!("9shop.hold@1"),
        json!("shOp.hold@1"),
        json!(long_name),
        json!(long_version),
        json!("wait@1+2"),
        json!(1),
    ];
    for kind in written {
        let refused = refused_with("/nodes/3/kind", Some(kind.clone()));
        assert_eq!(
            refused,
            [found("/nodes/3/kind", Rule::NotAName, message)],
            "{kind}"
        );
    }
}

/// A kind with no namespace that is not kinegraph's own, at version `1`, is refused as one that
/// kinegraph does not carry.
///
/// Scenario: the wait's kind is `wiat@1`, in another document `wait@2`, and in a third
/// `if_else@1`.
///
/// Expected behavior:
/// - one finding each, at the kind, which names it.
#[test]
fn a_kind_with_no_namespace_that_kinegraph_does_not_carry_is_refused() {
    for kind in ["wiat@1", "wait@2", "if_else@1"] {
        let message = format!(
            "kinegraph carries no kind \"{kind}\", and a kind with no namespace is one of its \
             own, at version 1."
        );
        let refused = refused_with("/nodes/3/kind", Some(json!(kind)));
        assert_eq!(
            refused,
            [found("/nodes/3/kind", Rule::UnknownReference, &message)]
        );
    }
}

/// A node of a kind that this build does not check is refused, with a finding that says so,
/// and the document gives no graph: one of kinegraph's own, and one with a namespace.
///
/// Scenario: the wait is made a node of each of kinegraph's thirteen other kinds, at version
/// `1`.
///
/// Expected behavior:
/// - one finding each, at the kind: "This build does not check" and the kind.
#[test]
fn a_node_of_a_kind_that_this_build_does_not_check_is_refused() {
    let kinds = [
        "map@1",
        "collect@1",
        "emit@1",
        "receive@1",
        "call@1",
        "approval@1",
        "on_call@1",
        "on_webhook@1",
        "placeholder@1",
        "http_request@1",
        "webhook@1",
        "llm@1",
        "agent@1",
    ];
    for kind in kinds {
        let message = format!("This build does not check \"{kind}\".");
        let refused = refused_with("/nodes/3/kind", Some(json!(kind)));
        assert_eq!(
            refused,
            [found("/nodes/3/kind", Rule::NotChecked, &message)]
        );
    }
}

/// A list of message edges that holds one is refused with a finding that says that this build
/// does not check them, and an empty one is taken.
///
/// Scenario: the document is given a list that holds one message edge, and in another an
/// empty list.
///
/// Expected behavior:
/// - one finding, at the list;
/// - the document with the empty list is a graph.
#[test]
fn a_message_edge_is_refused_as_not_checked_and_an_empty_list_is_taken() {
    let message = json!({"id": "nudge", "from": "amount", "to": "route", "receive": "nudged"});
    let refused = refused_with("/messages", Some(json!([message])));
    let says = "This build does not check \"messages\".";
    assert_eq!(refused, [found("/messages", Rule::NotChecked, says)]);
    let empty = crate::document::changed(document(), "/messages", Some(json!([])));
    assert!(checked(&empty).is_ok());
}
