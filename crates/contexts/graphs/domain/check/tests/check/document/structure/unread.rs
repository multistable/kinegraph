// SPDX-License-Identifier: Apache-2.0
//! What the check judges of a document's structure where some of it is unread: what was not read
//! is judged by nothing that reads it, each judgment is made where something that it does not
//! read is unread, and none is made where what it reads is unread.

use graphs::Rule;
use serde_json::json;

use super::NOT_A_NAME;
use crate::document::{changed, document, found, refused, refused_with};

/// What the check has not read is judged by nothing that reads it: the ports of a node whose
/// kind it does not check, whether a node is entered while an edge's end is unread, and whether
/// there is a trigger while a node's kind is unread.
///
/// Scenario: the wait is made a node of `placeholder@1`, with an edge from its port `later`; in a
/// second document an edge's `to` is a number; in a third the start is of `on_call@1`.
///
/// Expected behavior:
/// - the edge from `later` is not refused for its port: only the kind's finding is made;
/// - the node that the unread `to` was to enter is not refused as entered by no edge;
/// - the document of `on_call@1` is not refused for having no trigger.
#[test]
fn what_was_not_read_is_judged_by_nothing() {
    let kind = changed(document(), "/nodes/3/kind", Some(json!("placeholder@1")));
    let later = json!({"from": "hold", "port": "later", "to": "done"});
    let message = "This build does not check \"placeholder@1\".";
    let only = refused(&changed(kind, "/edges/4", Some(later)));
    assert_eq!(only, [found("/nodes/3/kind", Rule::NotChecked, message)]);
    let unread = refused_with("/edges/0/to", Some(json!(7)));
    let message = "This is not a name, which is one or more of letters, digits, `_` and `-`.";
    assert_eq!(unread, [found("/edges/0/to", Rule::NotAName, message)]);
    let call = refused_with("/nodes/0/kind", Some(json!("on_call@1")));
    let message = "This build does not check \"on_call@1\".";
    assert_eq!(call, [found("/nodes/0/kind", Rule::NotChecked, message)]);
}

/// Each judgment is made where something that it does not read is unread: an edge's port that
/// is no name stops no judgment that reads no port.
///
/// Scenario: an edge's port is a number in each of four documents: the switch's edge to the
/// wait, beside a transform that no edge enters, and beside an edge that closes a cycle; an
/// edge that leaves and enters the last transform; and an edge into a second start. In a fifth
/// document the edge from the start has a `to` that is a number, beside an edge that closes a
/// cycle.
///
/// Expected behavior:
/// - each port that is a number is refused, and beside it: the transform that no edge enters;
///   the edge that closes the cycle; the edge that leaves and enters one node; the edge into
///   the trigger;
/// - the `to` that is a number is refused, and the edge that closes the cycle beside it.
#[test]
fn a_judgment_is_made_where_what_it_does_not_read_is_unread() {
    let port = || changed(document(), "/edges/2/port", Some(json!(7)));
    let entered = "No edge enters this node, and every node but a trigger and a receive has one.";
    assert_eq!(
        refused(&changed(port(), "/edges/0", None)),
        [
            found("/nodes/1", Rule::NoInEdge, entered),
            found("/edges/1/port", Rule::NotAName, NOT_A_NAME)
        ]
    );
    let cycle = "This edge closes a cycle, \"amount\" → \"route\" → \"hold\" → \"done\" → \
                 \"amount\", and a graph has none.";
    let back = json!({"from": "done", "to": "amount"});
    assert_eq!(
        refused(&changed(port(), "/edges/5", Some(back.clone()))),
        [
            found("/edges/2/port", Rule::NotAName, NOT_A_NAME),
            found("/edges/5", Rule::Cycle, cycle)
        ]
    );
    let itself = json!({"from": "done", "port": 7, "to": "done"});
    let message = "This edge leaves and enters \"done\", and an edge enters another node than it \
                   leaves.";
    assert_eq!(
        refused_with("/edges/5", Some(itself)),
        [
            found("/edges/5", Rule::Cycle, message),
            found("/edges/5/port", Rule::NotAName, NOT_A_NAME)
        ]
    );
    let again = json!({"id": "again", "kind": "on_start@1"});
    let into = json!({"from": "again", "port": 7, "to": "start"});
    let triggered = changed(
        changed(document(), "/nodes/5", Some(again)),
        "/edges/5",
        Some(into),
    );
    let message = "The node \"start\" is a trigger, and no edge enters a trigger.";
    assert_eq!(
        refused(&triggered),
        [
            found("/edges/5/port", Rule::NotAName, NOT_A_NAME),
            found("/edges/5/to", Rule::InEdgeNotTaken, message)
        ]
    );
    let unread = changed(document(), "/edges/0/to", Some(json!(7)));
    assert_eq!(
        refused(&changed(unread, "/edges/5", Some(back))),
        [
            found("/edges/0/to", Rule::NotAName, NOT_A_NAME),
            found("/edges/5", Rule::Cycle, cycle)
        ]
    );
}

/// No judgment is made where what it reads is unread: whether a switch's port leads somewhere
/// waits for every edge's `from`, and for the port of every edge that leaves the switch.
///
/// Scenario: the edge from the switch's `small` port has a `from` that is a number; in a second
/// document it has a port that is a number. Either way no read edge leaves `small`.
///
/// Expected behavior:
/// - each document has one finding, of the value that is no name, and none that `small` leads
///   nowhere.
#[test]
fn a_judgment_is_not_made_where_what_it_reads_is_unread() {
    assert_eq!(
        refused_with("/edges/3/from", Some(json!(7))),
        [found("/edges/3/from", Rule::NotAName, NOT_A_NAME)]
    );
    assert_eq!(
        refused_with("/edges/3/port", Some(json!(7))),
        [found("/edges/3/port", Rule::NotAName, NOT_A_NAME)]
    );
}
