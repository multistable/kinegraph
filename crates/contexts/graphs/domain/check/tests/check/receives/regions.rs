// SPDX-License-Identifier: Apache-2.0
//! What a receive's region refuses (foundations §2.1): a join that needs its in-edges to agree,
//! where they agree under no tag, as one table of small graphs with each one's answer; and a process
//! that emits more than once on a port. And what stands in a region as it does outside one.

use graphs::Rule;
use kinegraph_check::LockFile;
use serde_json::{Value, json};

use super::found_of;
use crate::document::{Found, changed, checked, checked_beside, found};
use crate::lock::{pack, projects};
use crate::reads::{expr, transform};

/// What the check answers of a node's join.
#[derive(Debug, Clone, Copy)]
enum Answer {
    /// The document is a graph.
    Taken,
    /// The join is refused, since the node's in-edges come from receives that share no tag.
    NoMessage,
    /// The join is refused, since two triggers lead to the node.
    TwoTriggers,
}

use Answer::{NoMessage, Taken, TwoTriggers};

/// A small graph: what leads to `n`, its edges as [`of`] takes them, and what the check answers of
/// each join that `n` states, or of none.
type Row = (
    &'static str,
    &'static str,
    &'static [(Option<&'static str>, Answer)],
);

/// Each way in which a node's in-edges agree under one tag, or under none (foundations §2.1).
const TABLE: &[Row] = &[
    (
        "a trigger and a receive",
        "start>n ask>n",
        &[
            (Some("all_success"), Taken),
            (Some("none_failed_min_one_success"), Taken),
            (Some("all_done"), Taken),
            (Some("any_success"), Taken),
            (Some("any_failed"), Taken),
            (Some("all_failed"), Taken),
        ],
    ),
    (
        "two receives",
        "ask>n tell>n",
        &[
            (Some("all_success"), NoMessage),
            (Some("none_failed_min_one_success"), Taken),
            (Some("all_done"), Taken),
            (Some("any_success"), Taken),
            (Some("any_failed"), Taken),
            (Some("all_failed"), NoMessage),
        ],
    ),
    (
        "a trigger and two receives",
        "start>n ask>n tell>n",
        &[
            (Some("all_success"), NoMessage),
            (Some("any_success"), Taken),
        ],
    ),
    (
        "two nodes of one region",
        "ask>a ask>b a>n b>n",
        &[(Some("all_success"), Taken), (Some("all_failed"), Taken)],
    ),
    (
        "a receive and a node of its region",
        "ask>a ask>n a>n",
        &[(Some("all_success"), Taken)],
    ),
    (
        "a node of a region and a node of the root region",
        "ask>a start>b a>n b>n",
        &[(Some("all_success"), Taken), (Some("all_failed"), Taken)],
    ),
    (
        "nodes of two regions, each some way from its receive",
        "ask>a a>b b>c tell>d d>e c>n e>n",
        &[(Some("all_success"), NoMessage), (Some("all_done"), Taken)],
    ),
    (
        "a node that two receives reach, and one of the two",
        "ask>a tell>a a>n tell>n",
        &[(Some("all_success"), Taken)],
    ),
    (
        "three nodes, each two of which share a receive that the third has not",
        "ask>a tell>a tell>b hear>b hear>c ask>c a>n b>n c>n",
        &[(Some("all_success"), NoMessage)],
    ),
    (
        "two triggers",
        "start>n again>n",
        &[
            (Some("all_success"), TwoTriggers),
            (Some("all_failed"), TwoTriggers),
            (Some("any_success"), Taken),
        ],
    ),
    (
        "two triggers and a receive",
        "start>n again>n ask>n",
        &[(Some("all_success"), TwoTriggers)],
    ),
    (
        "two triggers, each through a node",
        "start>a again>b a>n b>n",
        &[(Some("all_success"), Taken)],
    ),
    (
        "one in-edge, of a node of two regions",
        "ask>a tell>a a>n",
        &[(None, Taken), (Some("all_success"), Taken)],
    ),
];

/// Returns the document of the nodes that `edges` names, each edge written `from>to`, with `n`
/// joining by `join` where it is given: `start` and `again` are triggers; `ask`, `tell` and `hear`
/// receives, each named by its id; and any other a transform, which joins by `any_success` where
/// more than one edge enters it. `start` stands in it whether or not an edge names it.
fn of(edges: &str, join: Option<&str>) -> Value {
    let edges: Vec<(&str, &str)> = (edges.split_whitespace())
        .map(|edge| edge.split_once('>').unwrap())
        .collect();
    let mut ids = vec!["start"];
    for id in edges.iter().flat_map(|(from, to)| [*from, *to]) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let node = |id: &str| match id {
        "start" | "again" => json!({"id": id, "kind": "on_start@1"}),
        "ask" | "tell" | "hear" => json!({"id": id, "kind": "receive@1", "with": {"name": id}}),
        _ => {
            let mut node = transform(id, &json!(1));
            let entering = edges.iter().filter(|(_, to)| *to == id).count();
            let join = if id == "n" {
                join
            } else {
                (entering > 1).then_some("any_success")
            };
            if let Some(join) = join {
                node["join"] = json!(join);
            }
            node
        }
    };
    let nodes: Vec<Value> = ids.into_iter().map(node).collect();
    let edges: Vec<Value> = (edges.iter())
        .map(|(from, to)| crate::reads::edge(from, to))
        .collect();
    json!({"kinegraph": 1, "name": "regions", "nodes": nodes, "edges": edges})
}

/// Returns the findings of [`of`] that `answer` says, at the join of `n`.
fn answered(document: &Value, join: Option<&str>, answer: Answer) -> Vec<Found> {
    let why = match answer {
        Taken => return Vec::new(),
        NoMessage => {
            "The edges that enter this node come from different receives, and no one message \
             reaches them all"
        }
        TwoTriggers => {
            "Edges from the triggers \"start\", \"again\" enter this node, and a run starts from \
             one trigger"
        }
    };
    let nodes = document["nodes"].as_array().unwrap();
    let n = nodes.iter().position(|node| node["id"] == "n").unwrap();
    let says = format!(
        "{why}, so its join \"{}\" is never satisfied: a join here is one of \
         none_failed_min_one_success, all_done, any_success, any_failed.",
        join.unwrap()
    );
    vec![found(&format!("/nodes/{n}/join"), Rule::NotOneOf, &says)]
}

/// `all_success` and `all_failed` stand on a node only where all of its in-edges read something under
/// one tag, and where no two of them leave triggers; every other join stands on any node
/// (foundations §2.1).
///
/// Scenario: the graphs of [`TABLE`], each of the edges that it writes as `from>to`, in which the node
/// `n` joins by each of the joins beside it, or states none. `start` and `again` are triggers, `ask`,
/// `tell` and `hear` receives, and any other node a transform.
///
/// Expected behavior:
/// - each document is taken, or refused by one finding at the join of `n`, as the table says beside
///   the join.
#[test]
fn a_join_that_needs_its_in_edges_to_agree_stands_where_one_tag_reaches_them_all() {
    for (named, edges, joins) in TABLE {
        for (join, answer) in *joins {
            let document = of(edges, *join);
            assert_eq!(
                found_of(&document),
                answered(&document, *join, *answer),
                "{named}, by {join:?}"
            );
        }
    }
}

/// Each node that settles once stands in a region as it does outside one, and what stands there
/// reads the receive and the nodes between (foundations §2.1, types §2.2, rule 1).
///
/// Scenario: after the receive `ask` a wait `hold`, after it a switch `route` whose cases read the
/// message, and after its ports a transform `big`, which an edge's guard on the message leads to, and
/// an effect, which reads the message.
///
/// Expected behavior:
/// - the document is a graph.
#[test]
fn a_wait_a_switch_and_an_effect_stand_in_a_region() {
    let document = json!({
        "kinegraph": 1,
        "name": "asked",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "ask", "kind": "receive@1", "with": {"name": "ask"}},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": expr("steps.ask.output.seconds")}},
            {"id": "route", "kind": "switch@1", "with": {
                "cases": [{"port": "large", "when": expr("steps.ask.output.cents > 100")}],
                "default_port": "small"
            }},
            transform("big", &expr("steps.hold.output.waited_seconds")),
            {"id": "ping", "kind": "shop.ping@1", "with": {"by": expr("steps.ask.output.by")}}
        ],
        "edges": [
            {"from": "ask", "to": "hold"},
            {"from": "hold", "to": "route"},
            {"from": "route", "port": "large", "to": "big", "when": expr("steps.ask.output.by = 'Ann'")},
            {"from": "route", "port": "small", "to": "ping"}
        ]
    });
    let config = json!({"type": "object", "properties": {"by": {"type": "string", "x-takes": "expression"}}, "additionalProperties": false});
    let ping = projects::effect("shop.ping", "1", "Ping a desk.");
    let ping = changed(ping, "/config", Some(config));
    let checked = checked_beside(&document, &projects::lock_file(&[ping]));
    assert_eq!(checked.err(), None);
}

/// Returns the document of a start, the receive `ask`, a transform `told` after it, and `pack`, a node
/// of `shop.pack@1`, which `from` leads to.
fn packing(from: &[&str]) -> Value {
    let mut edges = vec![json!({"from": "ask", "to": "told"})];
    edges.extend(from.iter().map(|from| json!({"from": from, "to": "pack"})));
    let mut pack = json!({"id": "pack", "kind": "shop.pack@1", "with": {"order_id": "o1"}});
    if from.len() > 1 {
        pack["join"] = json!("any_success");
    }
    json!({
        "kinegraph": 1,
        "name": "packing",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "ask", "kind": "receive@1", "with": {"name": "ask"}},
            transform("told", &json!(1)),
            pack
        ],
        "edges": edges
    })
}

/// Returns the finding at `at` of an edge that leads `pack` into the region of `ask`.
fn led_in(at: &str) -> Found {
    let says = "This edge leads \"pack\" into the region that the receive \"ask\" opens, and no \
                node there emits more than once on one port, as \"pack\" may on \"boxed\".";
    found(at, Rule::InEdgeNotTaken, says)
}

/// In a region, no node emits more than once on one port, since each such emission would open a
/// region inside another (foundations §2.1); a process whose every port emits once stands there,
/// whether or not each port closes (manifest §3).
///
/// Scenario: `pack`, a mounted process's node whose port `boxed` does not close and has a cap of 20,
/// and is left by no edge, is entered from `told`, in the region of the receive `ask`; from `ask`
/// itself; from the start, from `told` and from `ask`; and from the start alone. The first is checked
/// again beside a manifest whose `boxed` states no cap, and so emits once.
///
/// Expected behavior:
/// - each edge from the region into `pack` is refused at its `to`, which names the port;
/// - the edge from the start is taken, beside them and alone;
/// - beside the port of one emission, the document is taken.
#[test]
fn a_process_that_emits_more_than_once_on_a_port_stands_in_no_region() {
    let beside = |document: &Value, lock_file: &LockFile| {
        checked_beside(document, lock_file)
            .err()
            .unwrap_or_default()
    };
    let packs = projects::lock_file(&[pack()]);
    assert_eq!(beside(&packing(&["told"]), &packs), [led_in("/edges/1/to")]);
    assert_eq!(beside(&packing(&["ask"]), &packs), [led_in("/edges/1/to")]);
    assert_eq!(
        beside(&packing(&["start", "told", "ask"]), &packs),
        [led_in("/edges/2/to"), led_in("/edges/3/to")]
    );
    assert_eq!(beside(&packing(&["start"]), &packs), []);

    let once = changed(pack(), "/ports/boxed/cap", None);
    let once = projects::lock_file(&[once]);
    assert_eq!(beside(&packing(&["told"]), &once), []);
}

/// That a node's in-edges agree under no tag is judged only where the regions were read whole, so
/// that a fault elsewhere gives no second finding; an edge into a region that a process may not stand
/// in is judged wherever it was read.
///
/// Scenario: a document in which the receives `ask` and `tell` lead to `n`, which joins by
/// `all_success`, with one thing more at a time: a node of a kind that this build does not check; an
/// edge whose `to` is a number; an edge into a node that the document does not hold; and an edge that
/// leaves `pack` by a port that does not close. Then the first, with `pack` after `ask`.
///
/// Expected behavior:
/// - each is refused for the thing more alone;
/// - the last for that and for the edge into `pack`.
#[test]
fn an_agreement_is_judged_where_every_region_was_read() {
    let document = of("ask>n tell>n start>a", Some("all_success"));
    assert_eq!(checked(&document).unwrap_err().len(), 1);
    let packs = projects::lock_file(&[pack()]);
    let refused = |document: &Value| checked_beside(document, &packs).unwrap_err();

    let map = json!({"id": "each", "kind": "map@1"});
    let unchecked = changed(document.clone(), "/nodes/5", Some(map));
    let unchecked = changed(
        unchecked,
        "/edges/3",
        Some(json!({"from": "a", "to": "each"})),
    );
    let says = "This build does not check \"map@1\".";
    let not_checked = found("/nodes/5/kind", Rule::NotChecked, says);
    assert_eq!(refused(&unchecked), std::slice::from_ref(&not_checked));

    let unread = changed(
        document.clone(),
        "/edges/3",
        Some(json!({"from": "a", "to": 7})),
    );
    let says = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";
    assert_eq!(
        refused(&unread),
        [found("/edges/3/to", Rule::NotAName, says)]
    );

    let nowhere = changed(
        document.clone(),
        "/edges/3",
        Some(json!({"from": "a", "to": "b"})),
    );
    let says = "The document holds no node \"b\".";
    let expected = [found("/edges/3/to", Rule::UnknownReference, says)];
    assert_eq!(refused(&nowhere), expected);

    let pack = json!({"id": "pack", "kind": "shop.pack@1", "with": {"order_id": "o1"}});
    let open = changed(document, "/nodes/5", Some(pack.clone()));
    let open = changed(open, "/edges/3", Some(json!({"from": "a", "to": "pack"})));
    let open = changed(open, "/nodes/6", Some(transform("box", &json!(1))));
    let leaving = json!({"from": "pack", "port": "boxed", "to": "box"});
    let open = changed(open, "/edges/4", Some(leaving));
    let says = "This build does not check an edge that leaves \"boxed\", a port that does not \
                close, and so opens a region.";
    assert_eq!(
        refused(&open),
        [found("/edges/4/port", Rule::NotChecked, says)]
    );

    let both = changed(unchecked, "/nodes/6", Some(pack));
    let both = changed(both, "/edges/4", Some(json!({"from": "ask", "to": "pack"})));
    assert_eq!(refused(&both), [not_checked, led_in("/edges/4/to")]);
}
