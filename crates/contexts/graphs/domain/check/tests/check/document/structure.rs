// SPDX-License-Identifier: Apache-2.0
//! What the check refuses of a document's structure (document §7, 2 to 6; kinds §9, 2): ids
//! that two nodes share, edges that two write alike, an end or a port that is not there, an
//! edge into a trigger, a node that nothing enters, a document with no trigger, a cycle, and a
//! switch's case or port that leads nowhere; and what it does not judge where it read too
//! little.

use serde_json::json;

use crate::document::{changed, document, found, refused, refused_with};

/// A node whose id another node has before it is refused at its id.
///
/// Scenario: the wait is given the id of the transform before it, `amount`.
///
/// Expected behavior:
/// - one finding, at the wait's id.
#[test]
fn a_second_node_of_one_id_is_refused_at_its_id() {
    let message = "Another node has the id \"amount\", and an id names one node.";
    let refused = refused_with("/nodes/3/id", Some(json!("amount")));
    assert!(
        refused.contains(&found("/nodes/3/id", message)),
        "{refused:?}"
    );
}

/// An edge that leaves the port of one node for another, as an edge before it does, is
/// refused; one that differs from it in its port alone is not.
///
/// Scenario: the edge from the start to the transform is written a second time, once with
/// its port `main` written out; and, in another document, the edge from the switch's `large`
/// port is written again from its `small` port.
///
/// Expected behavior:
/// - the second edge is refused, with the port `main`;
/// - an edge from another port of the same two nodes is not refused as the same edge.
#[test]
fn a_second_edge_of_one_port_and_two_nodes_is_refused() {
    let again = json!({"from": "start", "port": "main", "to": "amount"});
    let message = "Another edge leaves the port \"main\" of \"start\" for \"amount\", and no two \
                   edges share all three.";
    assert_eq!(
        refused_with("/edges/5", Some(again)),
        [found("/edges/5", message)]
    );
    let small = json!({"from": "route", "port": "small", "to": "hold"});
    let other = changed(document(), "/edges/5", Some(small));
    assert!(crate::document::checked(&other).is_ok());
}

/// An end of an edge that names no node of the document is refused where it is written.
///
/// Scenario: one edge leaves `nowhere`, and another enters `elsewhere`.
///
/// Expected behavior:
/// - one finding at each, and none of the port that `nowhere` has.
#[test]
fn an_edge_s_end_that_names_no_node_is_refused() {
    let document = changed(document(), "/edges/0/from", Some(json!("nowhere")));
    let document = changed(document, "/edges/1/to", Some(json!("elsewhere")));
    let refused = refused(&document);
    assert!(refused.contains(&found(
        "/edges/0/from",
        "The document holds no node \"nowhere\"."
    )));
    assert!(refused.contains(&found(
        "/edges/1/to",
        "The document holds no node \"elsewhere\"."
    )));
}

/// An edge that leaves and enters one node is refused, and is no cycle of the graph's.
///
/// Scenario: an edge leaves the last transform and enters it.
///
/// Expected behavior:
/// - one finding, at the edge.
#[test]
fn an_edge_that_leaves_and_enters_one_node_is_refused() {
    let edge = json!({"from": "done", "to": "done"});
    let message = "This edge leaves and enters \"done\", and an edge enters another node than it \
                   leaves.";
    assert_eq!(
        refused_with("/edges/5", Some(edge)),
        [found("/edges/5", message)]
    );
}

/// The edge that closes a cycle is refused, with the nodes that the cycle runs through.
///
/// Scenario: an edge leaves the last transform and enters the first.
///
/// Expected behavior:
/// - one finding at that edge, which names the cycle from `amount` around to `amount`, the
///   longer way through the wait.
#[test]
fn the_edge_that_closes_a_cycle_is_refused() {
    let edge = json!({"from": "done", "to": "amount"});
    let message = "This edge closes a cycle, \"amount\" → \"route\" → \"hold\" → \"done\" → \
                   \"amount\", and a graph has none.";
    assert_eq!(
        refused_with("/edges/5", Some(edge)),
        [found("/edges/5", message)]
    );
}

/// A port that the node an edge leaves does not have is refused where it is written, or at the
/// edge where `main` is left out; the node's ports are named.
///
/// Scenario: an edge leaves the transform's `error` port, which no core kind has, and the
/// edge from the switch's `large` port is written with no port.
///
/// Expected behavior:
/// - one finding at the `error` port, which names `main`;
/// - one at the edge that leaves the switch by `main`, which names `large` and `small`.
#[test]
fn a_port_that_the_node_does_not_have_is_refused() {
    let error = json!({"from": "amount", "port": "error", "to": "done"});
    let document = changed(document(), "/edges/5", Some(error));
    let document = changed(document, "/edges/2/port", None);
    let refused = refused(&document);
    let message = "The node it leaves has no port \"error\", and its ports are \"main\".";
    assert!(
        refused.contains(&found("/edges/5/port", message)),
        "{refused:?}"
    );
    let message =
        "The node it leaves has no port \"main\", and its ports are \"large\", \"small\".";
    assert!(refused.contains(&found("/edges/2", message)), "{refused:?}");
}

/// An edge into a trigger is refused where it names the trigger.
///
/// Scenario: a second start, `again`, is added, with an edge from it into the first, which
/// closes no cycle.
///
/// Expected behavior:
/// - one finding, at the edge's `to`.
#[test]
fn an_edge_into_a_trigger_is_refused() {
    let again = json!({"id": "again", "kind": "on_start@1"});
    let document = changed(document(), "/nodes/5", Some(again));
    let edge = json!({"from": "again", "to": "start"});
    let message = "The node \"start\" is a trigger, and no edge enters a trigger.";
    let refused = refused(&changed(document, "/edges/5", Some(edge)));
    assert_eq!(refused, [found("/edges/5/to", message)]);
}

/// A node that is no trigger, and that no edge enters, is refused.
///
/// Scenario: the edge from the start to the transform is removed.
///
/// Expected behavior:
/// - one finding, at the transform.
#[test]
fn a_node_that_no_edge_enters_is_refused() {
    let message = "No edge enters this node, and every node but a trigger and a receive has one.";
    assert_eq!(refused_with("/edges/0", None), [found("/nodes/1", message)]);
}

/// A document with no trigger is refused at its nodes.
///
/// Scenario: the start is made a transform.
///
/// Expected behavior:
/// - a finding at the list of nodes, beside the one of the former start, which no edge enters.
#[test]
fn a_document_with_no_trigger_is_refused() {
    let transform = json!({"id": "start", "kind": "transform@1", "with": {"value": 1}});
    let document = changed(document(), "/nodes/0", Some(transform));
    let refused = refused(&document);
    let message = "The document holds no trigger, and a run starts from one.";
    assert!(refused.contains(&found("/nodes", message)), "{refused:?}");
}

/// A switch with no case, with two cases of one port, or with a port that no edge leaves is
/// refused (kinds §9, 2).
///
/// Scenario: the switch's cases are emptied; in a second document a second case names `large`;
/// in a third the edge from its `small` port is removed; in a fourth, a case names `small` too.
///
/// Expected behavior:
/// - no case: a finding at the list of cases, and one at the edge that leaves `large`, which
///   it no longer has;
/// - a second case of `large`: a finding at its port;
/// - `small` leads nowhere: a finding at the default port that names it, or, where a case
///   names it too, one finding, at the case.
#[test]
fn a_switch_with_no_case_a_port_twice_or_a_port_that_leads_nowhere_is_refused() {
    let refused_empty = refused_with("/nodes/2/with/cases", Some(json!([])));
    let message = "A switch has at least one case, and this list holds none.";
    assert!(refused_empty.contains(&found("/nodes/2/with/cases", message)));
    let again = json!({"port": "large", "when": {"$expr": "false"}});
    let message = "Another case names the port \"large\", and each case names a port of its own.";
    let twice = refused_with("/nodes/2/with/cases/1", Some(again));
    assert_eq!(twice, [found("/nodes/2/with/cases/1/port", message)]);
    let message = "No edge leaves the port \"small\", and every port of a switch leads somewhere.";
    let nowhere = refused_with("/edges/3", None);
    assert!(
        nowhere.contains(&found("/nodes/2/with/default_port", message)),
        "{nowhere:?}"
    );
    let small = json!({"port": "small", "when": {"$expr": "false"}});
    let twice = changed(
        changed(document(), "/nodes/2/with/cases/1", Some(small)),
        "/edges/3",
        None,
    );
    let refused = refused(&twice);
    let at_case: Vec<_> = refused.iter().filter(|(_, said)| said == message).collect();
    assert_eq!(at_case, [&found("/nodes/2/with/cases/1/port", message)]);
}

/// What the check has not read is judged by nothing that reads it: the ports of a node whose
/// kind it does not check, whether a node is entered while an edge's end is unread, and whether
/// there is a trigger while a node's kind is unread.
///
/// Scenario: the wait is made a node of `shop.hold@1`, with an edge from its port `later`; in a
/// second document an edge's `to` is a number; in a third the start is of `on_call@1`.
///
/// Expected behavior:
/// - the edge from `later` is not refused for its port: only the kind's finding is made;
/// - the node that the unread `to` was to enter is not refused as entered by no edge;
/// - the document of `on_call@1` is not refused for having no trigger.
#[test]
fn what_was_not_read_is_judged_by_nothing() {
    let kind = changed(document(), "/nodes/3/kind", Some(json!("shop.hold@1")));
    let later = json!({"from": "hold", "port": "later", "to": "done"});
    let message = "This build does not check \"shop.hold@1\".";
    let only = refused(&changed(kind, "/edges/4", Some(later)));
    assert_eq!(only, [found("/nodes/3/kind", message)]);
    let unread = refused_with("/edges/0/to", Some(json!(7)));
    let message = "This is not a name, which is one or more of letters, digits, `_` and `-`.";
    assert_eq!(unread, [found("/edges/0/to", message)]);
    let call = refused_with("/nodes/0/kind", Some(json!("on_call@1")));
    let message = "This build does not check \"on_call@1\".";
    assert_eq!(call, [found("/nodes/0/kind", message)]);
}
