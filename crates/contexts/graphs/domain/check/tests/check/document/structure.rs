// SPDX-License-Identifier: Apache-2.0
//! What the check refuses of a document's structure (document §7, 2 to 6; foundations §2.2;
//! kinds §9, 2): ids that two nodes share, edges that two write alike, an end or a port that is
//! not there, an edge into a trigger, a node that nothing enters, a node of several in-edges
//! that names no join, a document with no trigger, a cycle, a switch's case or port that leads
//! nowhere or names `error`, and an edge on the port `error` of a node that does not say
//! `continue`; and, in [`unread`], what it judges where some of the structure is unread.

use graphs::{Name, Rule};
use kinegraph_check::Edge;
use serde_json::json;

use crate::document::{changed, checked, document, found, refused, refused_with};

mod unread;

/// The finding of a value that is no name.
const NOT_A_NAME: &str = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";

/// A node whose id another node has before it is refused at its id.
///
/// Scenario: the wait is given the id of the transform before it, `amount`.
///
/// Expected behavior:
/// - three findings: at the wait's id; and at the two ends that name `hold`, which no node is
///   now, the edge that enters it from the switch and the edge that leaves it.
#[test]
fn a_second_node_of_one_id_is_refused_at_its_id() {
    let message = "Another node has the id \"amount\", and an id names one node.";
    let refused = refused_with("/nodes/3/id", Some(json!("amount")));
    let hold = "The document holds no node \"hold\".";
    let expected = [
        found("/nodes/3/id", Rule::StatedTwice, message),
        found("/edges/2/to", Rule::UnknownReference, hold),
        found("/edges/4/from", Rule::UnknownReference, hold),
    ];
    assert_eq!(refused, expected);
}

/// An edge that leaves the port of one node for another, as an edge before it does, is
/// refused; one that differs from it in its port alone is not.
///
/// Scenario: the edge from the start to the transform, which names no join, is written a
/// second time, with its port `main` written out; and, in another document, the edge from the
/// switch's `large` port is written again from its `small` port, and the wait that both enter
/// names its join, as a node of two in-edges does.
///
/// Expected behavior:
/// - the second edge is refused, with the port `main`, and it is no second in-edge of the
///   transform, which needs no join: one finding;
/// - an edge from another port of the same two nodes is not refused as the same edge.
#[test]
fn a_second_edge_of_one_port_and_two_nodes_is_refused() {
    let again = json!({"from": "start", "port": "main", "to": "amount"});
    let message = "Another edge leaves the port \"main\" of \"start\" for \"amount\", and no two \
                   edges share all three.";
    assert_eq!(
        refused_with("/edges/5", Some(again)),
        [found("/edges/5", Rule::StatedTwice, message)]
    );
    let joined = changed(document(), "/nodes/3/join", Some(json!("any_success")));
    let small = json!({"from": "route", "port": "small", "to": "hold"});
    let other = changed(joined, "/edges/5", Some(small));
    assert!(crate::document::checked(&other).is_ok());
}

/// An end of an edge that names no node of the document is refused where it is written.
///
/// Scenario: one edge leaves `nowhere`, and another enters `elsewhere`.
///
/// Expected behavior:
/// - one finding at each, and none of the port that `nowhere` has;
/// - one at the switch, which the edge to `elsewhere` entered, and which no edge enters now.
#[test]
fn an_edge_s_end_that_names_no_node_is_refused() {
    let document = changed(document(), "/edges/0/from", Some(json!("nowhere")));
    let document = changed(document, "/edges/1/to", Some(json!("elsewhere")));
    let entered = "No edge enters this node, and every node but a trigger and a receive has one.";
    let expected = [
        found("/nodes/2", Rule::NoInEdge, entered),
        found(
            "/edges/0/from",
            Rule::UnknownReference,
            "The document holds no node \"nowhere\".",
        ),
        found(
            "/edges/1/to",
            Rule::UnknownReference,
            "The document holds no node \"elsewhere\".",
        ),
    ];
    assert_eq!(refused(&document), expected);
}

/// An edge that leaves and enters one node is refused, and is no cycle of the graph's.
///
/// Scenario: an edge leaves the last transform and enters it; and, in a second document, an
/// edge leaves the first transform, which one other edge enters and which names no join, and
/// enters it.
///
/// Expected behavior:
/// - one finding, at the edge, each time: the edge is no second in-edge of the first transform,
///   which needs no join.
#[test]
fn an_edge_that_leaves_and_enters_one_node_is_refused() {
    let edge = json!({"from": "done", "to": "done"});
    let message = "This edge leaves and enters \"done\", and an edge enters another node than it \
                   leaves.";
    assert_eq!(
        refused_with("/edges/5", Some(edge)),
        [found("/edges/5", Rule::Cycle, message)]
    );
    let edge = json!({"from": "amount", "to": "amount"});
    let message = "This edge leaves and enters \"amount\", and an edge enters another node than \
                   it leaves.";
    assert_eq!(
        refused_with("/edges/5", Some(edge)),
        [found("/edges/5", Rule::Cycle, message)]
    );
}

/// The edge that closes a cycle is refused, with the nodes that the cycle runs through, whether
/// or not a trigger reaches the cycle.
///
/// Scenario: an edge leaves the last transform and enters the first, which names no join; and,
/// in a second document, two transforms `x` and `y` each enter the other, beside a start that
/// leads nowhere.
///
/// Expected behavior:
/// - one finding at that edge, which names the cycle from `amount` around to `amount`, the
///   longer way through the wait: the edge that closes it is no second in-edge of `amount`;
/// - one finding at the edge from `y` to `x`, which names the cycle `x` → `y` → `x`.
#[test]
fn the_edge_that_closes_a_cycle_is_refused() {
    let edge = json!({"from": "done", "to": "amount"});
    let message = "This edge closes a cycle, \"amount\" → \"route\" → \"hold\" → \"done\" → \
                   \"amount\", and a graph has none.";
    assert_eq!(
        refused_with("/edges/5", Some(edge)),
        [found("/edges/5", Rule::Cycle, message)]
    );
    let apart = json!({
        "kinegraph": 1,
        "name": "apart",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "x", "kind": "transform@1", "with": {"value": 1}},
            {"id": "y", "kind": "transform@1", "with": {"value": 2}}
        ],
        "edges": [{"from": "x", "to": "y"}, {"from": "y", "to": "x"}]
    });
    let message = "This edge closes a cycle, \"x\" → \"y\" → \"x\", and a graph has none.";
    assert_eq!(refused(&apart), [found("/edges/1", Rule::Cycle, message)]);
}

/// A port that the node an edge leaves does not have is refused where it is written, or at the
/// edge where `main` is left out; the node's ports are named.
///
/// Scenario: an edge leaves the transform's `failed` port, which no core kind has, and the
/// edge from the switch's `large` port is written with no port.
///
/// Expected behavior:
/// - one finding at the `failed` port, which names `main` and `error`;
/// - one at the edge that leaves the switch by `main`, which names `large`, `small` and `error`.
#[test]
fn a_port_that_the_node_does_not_have_is_refused() {
    let failed = json!({"from": "amount", "port": "failed", "to": "done"});
    let document = changed(document(), "/edges/5", Some(failed));
    let document = changed(document, "/edges/2/port", None);
    let refused = refused(&document);
    let message =
        "The node it leaves has no port \"failed\", and its ports are \"main\", \"error\".";
    assert!(
        refused.contains(&found("/edges/5/port", Rule::UnknownReference, message)),
        "{refused:?}"
    );
    let message = "The node it leaves has no port \"main\", and its ports are \"large\", \
                   \"small\", \"error\".";
    assert!(
        refused.contains(&found("/edges/2", Rule::UnknownReference, message)),
        "{refused:?}"
    );
}

/// An edge into a trigger is refused where it names the trigger.
///
/// Scenario: a second start, `again`, is added, with an edge from it into the first, which
/// closes no cycle; and, in a second document, a third start, `other`, with an edge from it
/// into the first too.
///
/// Expected behavior:
/// - one finding, at the edge's `to`;
/// - one at each of the two edges' `to`, and none that more than one edge enters the start,
///   which names no join: an edge into a trigger is no in-edge of it.
#[test]
fn an_edge_into_a_trigger_is_refused() {
    let again = json!({"id": "again", "kind": "on_start@1"});
    let document = changed(document(), "/nodes/5", Some(again));
    let edge = json!({"from": "again", "to": "start"});
    let message = "The node \"start\" is a trigger, and no edge enters a trigger.";
    let into = changed(document, "/edges/5", Some(edge));
    assert_eq!(
        refused(&into),
        [found("/edges/5/to", Rule::InEdgeNotTaken, message)]
    );
    let other = changed(
        into,
        "/nodes/6",
        Some(json!({"id": "other", "kind": "on_start@1"})),
    );
    let edge = json!({"from": "other", "to": "start"});
    let twice = refused(&changed(other, "/edges/6", Some(edge)));
    assert_eq!(
        twice,
        [
            found("/edges/5/to", Rule::InEdgeNotTaken, message),
            found("/edges/6/to", Rule::InEdgeNotTaken, message)
        ]
    );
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
    assert_eq!(
        refused_with("/edges/0", None),
        [found("/nodes/1", Rule::NoInEdge, message)]
    );
}

/// A document with no trigger is refused at its nodes.
///
/// Scenario: the start is made a transform.
///
/// Expected behavior:
/// - two findings: at the list of nodes, and at the former start, which no edge enters.
#[test]
fn a_document_with_no_trigger_is_refused() {
    let transform = json!({"id": "start", "kind": "transform@1", "with": {"value": 1}});
    let document = changed(document(), "/nodes/0", Some(transform));
    let message = "The document holds no trigger, and a run starts from one.";
    let entered = "No edge enters this node, and every node but a trigger and a receive has one.";
    let expected = [
        found("/nodes", Rule::NoTrigger, message),
        found("/nodes/0", Rule::NoInEdge, entered),
    ];
    assert_eq!(refused(&document), expected);
}

/// A switch with no case, with two cases of one port, or with a port that no edge leaves is
/// refused (kinds §9, 2).
///
/// Scenario: the switch's cases are emptied; in a second document a second case names `large`;
/// in a third the edge from its `small` port is removed; in a fourth, a case names `small` too.
///
/// Expected behavior:
/// - no case: one finding, at the list of cases; the switch's ports are not read, so the edges
///   that leave it are judged by none, though its default names one;
/// - a second case of `large`: a finding at its port;
/// - `small` leads nowhere: a finding at the default port that names it, or, where a case
///   names it too, one finding, at the case.
#[test]
fn a_switch_with_no_case_a_port_twice_or_a_port_that_leads_nowhere_is_refused() {
    let refused_empty = refused_with("/nodes/2/with/cases", Some(json!([])));
    let message = "A switch has at least one case, and this list holds none.";
    assert_eq!(
        refused_empty,
        [found("/nodes/2/with/cases", Rule::OutOfBounds, message)]
    );
    let again = json!({"port": "large", "when": {"$expr": "false"}});
    let message = "Another case names the port \"large\", and each case names a port of its own.";
    let twice = refused_with("/nodes/2/with/cases/1", Some(again));
    assert_eq!(
        twice,
        [found(
            "/nodes/2/with/cases/1/port",
            Rule::StatedTwice,
            message
        )]
    );
    let message = "No edge leaves the port \"small\", and every port that a switch's case or \
                   default names leads somewhere.";
    let nowhere = refused_with("/edges/3", None);
    assert_eq!(
        nowhere,
        [found(
            "/nodes/2/with/default_port",
            Rule::NoOutEdge,
            message
        )]
    );
    let small = json!({"port": "small", "when": {"$expr": "false"}});
    let twice = changed(
        changed(document(), "/nodes/2/with/cases/1", Some(small)),
        "/edges/3",
        None,
    );
    assert_eq!(
        refused(&twice),
        [found(
            "/nodes/2/with/cases/1/port",
            Rule::NoOutEdge,
            message
        )]
    );
}

/// Every node of kinegraph's own kinds has the port `error`, after its own, and an edge on it is
/// refused where the node does not say `on_error: continue` (foundations §2.2, §2.3).
///
/// Scenario: an edge leaves the port `error` of the start, of the transform, of the switch and of
/// the wait in turn, for the last transform; and then each says `on_error: continue`.
///
/// Expected behavior:
/// - each edge is refused at its port, as its node does not say `continue`;
/// - with `continue`, each document checks, and its edge leaves by `error`.
#[test]
fn an_edge_leaves_the_port_error_of_a_core_node_only_where_it_says_continue() {
    let message = "The node it leaves does not say \"on_error\": \"continue\", and only a node \
                   that says so has an edge on its port \"error\".";
    for (index, id) in ["start", "amount", "route", "hold"].into_iter().enumerate() {
        let error = json!({"from": id, "port": "error", "to": "done"});
        let document = changed(document(), "/edges/5", Some(error));
        assert_eq!(
            refused(&document),
            [found(
                "/edges/5/port",
                Rule::ErrorEdgeWithoutContinue,
                message
            )],
            "{id}"
        );
        let at = format!("/nodes/{index}/on_error");
        let document = changed(document, &at, Some(json!("continue")));
        let graph = checked(&document).unwrap();
        let from = Name(id.to_owned());
        let leaving: Vec<&Edge> = graph.out_edges(&from, &Name::error()).collect();
        assert_eq!(leaving.len(), 1, "{id}");
    }
}

/// Neither a switch's case nor its `default_port` names the port `error` (kinds §2, §9, 2), the one
/// name that a switch gives no port.
///
/// Scenario: the switch's first case names `error`; and, in another document, its default does. Then
/// the case, and the edge that leaves by it, name `failed`, and then `Error`.
///
/// Expected behavior:
/// - one finding each, at the `port` or the `default_port` that names `error`; the switch's ports are
///   then not read, so no edge that leaves it is judged by them;
/// - the documents of the two other names are taken.
#[test]
fn a_switch_s_case_or_default_that_names_the_port_error_is_refused() {
    let message = "Neither a case nor \"default_port\" names the port \"error\", which a \
                   node that settles once has.";
    let at = "/nodes/2/with/cases/0/port";
    assert_eq!(
        refused_with(at, Some(json!("error"))),
        [found(at, Rule::PortReserved, message)]
    );
    let at = "/nodes/2/with/default_port";
    assert_eq!(
        refused_with(at, Some(json!("error"))),
        [found(at, Rule::PortReserved, message)]
    );
    for name in ["failed", "Error"] {
        let named = changed(document(), "/nodes/2/with/cases/0/port", Some(json!(name)));
        let named = changed(named, "/edges/2/port", Some(json!(name)));
        assert!(checked(&named).is_ok(), "{name}");
    }
}

/// A node that more than one edge enters names its join, and one that one edge enters may leave
/// it out (foundations §2.2). Two `to`s that were read settle it, whatever `to` is unread.
///
/// Scenario: the last transform, which two edges enter, leaves its join out; in a second
/// document it writes a join that names none of the six; in a third it leaves its join out
/// while the edge from the start has a `to` that is a number; in a fourth it leaves its join out
/// while the edge into it from the wait has a port that is a number.
///
/// Expected behavior:
/// - one finding, at the transform;
/// - one finding, at the join that names none, and none that the transform names no join;
/// - two findings: at the transform, which two read edges enter, and at the `to` that is no
///   name;
/// - two findings: at the transform, since an edge whose port is unread still enters it, and at
///   the port that is no name.
#[test]
fn a_node_that_more_than_one_edge_enters_names_its_join() {
    let message = "More than one edge enters this node, and such a node names its join.";
    assert_eq!(
        refused_with("/nodes/4/join", None),
        [found("/nodes/4", Rule::FieldNotStated, message)]
    );
    let joins = "\"join\" is one of all_success, none_failed_min_one_success, all_done, \
                 any_success, any_failed, all_failed, and this value is none of them.";
    assert_eq!(
        refused_with("/nodes/4/join", Some(json!("most"))),
        [found("/nodes/4/join", Rule::NotOneOf, joins)]
    );
    let unread = changed(document(), "/nodes/4/join", None);
    assert_eq!(
        refused(&changed(unread, "/edges/0/to", Some(json!(7)))),
        [
            found("/nodes/4", Rule::FieldNotStated, message),
            found("/edges/0/to", Rule::NotAName, NOT_A_NAME)
        ]
    );
    let unread = changed(document(), "/nodes/4/join", None);
    assert_eq!(
        refused(&changed(unread, "/edges/4/port", Some(json!(7)))),
        [
            found("/nodes/4", Rule::FieldNotStated, message),
            found("/edges/4/port", Rule::NotAName, NOT_A_NAME)
        ]
    );
}
