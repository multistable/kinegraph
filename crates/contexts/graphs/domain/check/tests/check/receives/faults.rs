// SPDX-License-Identifier: Apache-2.0
//! What is judged of a join and of a region beside a fault elsewhere in the document (foundations
//! §2.1, types §3): that in-edges agree under no tag, only where every region was read whole; that two
//! triggers lead to a node, on the edges that leave them alone; and a trigger counted once, however
//! many of its edges lead to the node. So one fault has one finding.

use graphs::Rule;
use serde_json::{Value, json};

use super::found_of;
use super::regions::{led_in, of};
use crate::document::{Found, changed, checked, checked_beside, found};
use crate::lock::{pack, projects};
use crate::reads::{edge, transform};

/// The finding of a node of the kind `map@1` at `/nodes/5`.
fn not_checked() -> Found {
    let says = "This build does not check \"map@1\".";
    found("/nodes/5/kind", Rule::NotChecked, says)
}

/// Returns `document` with each value of `changes` at the place beside it.
fn with(document: &Value, changes: &[(&str, Value)]) -> Value {
    (changes.iter()).fold(document.clone(), |document, (at, value)| {
        changed(document, at, Some(value.clone()))
    })
}

/// That a node's in-edges agree under no tag is judged only where the regions were read whole, so
/// that a fault elsewhere gives no second finding (types §3).
///
/// Scenario: a document in which the receives `ask` and `tell` lead to `n`, which joins by
/// `all_success`, and the start to `a`, with one thing more at a time: a node of a kind that this
/// build does not check; an edge whose `to` is a number, whose `to` names no node, whose `from` names
/// none, and whose port is a number; an edge that leaves `pack` by a port that does not close; and a
/// trigger whose id is `ask`. And one in which `ask` leads to `n` by `a` and `tell` by `b`, where an
/// edge leads from `a` to `b` and one back; and the same without the first of the two.
///
/// Expected behavior:
/// - the document alone is refused, by one finding, at the join of `n`;
/// - each other is refused for the thing more alone;
/// - without the edge from `a` to `b`, the last is a graph, since `ask` and `tell` both reach `a`.
#[test]
fn an_agreement_is_judged_where_every_region_was_read() {
    let document = of("ask>n tell>n start>a", Some("all_success"));
    let [(at, rule, _)] = found_of(&document).try_into().unwrap();
    assert_eq!((at.as_str(), rule), ("/nodes/2/join", Rule::NotOneOf));

    let map = json!({"id": "each", "kind": "map@1"});
    let pack_node = json!({"id": "pack", "kind": "shop.pack@1", "with": {"order_id": "o1"}});
    let boxed = json!({"from": "pack", "port": "boxed", "to": "box"});
    let name = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";
    let nowhere = "The document holds no node \"b\".";
    let open = "This build does not check an edge that leaves \"boxed\", a port that does not \
                close, and so opens a region.";
    let twice = "Another node has the id \"ask\", and an id names one node.";
    let faults = [
        (
            with(
                &document,
                &[("/nodes/5", map), ("/edges/3", edge("a", "each"))],
            ),
            not_checked(),
        ),
        (
            with(&document, &[("/edges/3", json!({"from": "a", "to": 7}))]),
            found("/edges/3/to", Rule::NotAName, name),
        ),
        (
            with(&document, &[("/edges/3", edge("a", "b"))]),
            found("/edges/3/to", Rule::UnknownReference, nowhere),
        ),
        (
            with(&document, &[("/edges/2/from", json!("b"))]),
            found("/edges/2/from", Rule::UnknownReference, nowhere),
        ),
        (
            with(&document, &[("/edges/2/port", json!(7))]),
            found("/edges/2/port", Rule::NotAName, name),
        ),
        (
            with(
                &document,
                &[
                    ("/nodes/5", pack_node),
                    ("/edges/3", edge("a", "pack")),
                    ("/nodes/6", transform("box", &json!(1))),
                    ("/edges/4", boxed),
                ],
            ),
            found("/edges/4/port", Rule::NotChecked, open),
        ),
        (
            with(
                &document,
                &[("/nodes/5", json!({"id": "ask", "kind": "on_start@1"}))],
            ),
            found("/nodes/5/id", Rule::StatedTwice, twice),
        ),
        (
            of("ask>a a>b b>a tell>b a>n tell>n", Some("all_success")),
            found(
                "/edges/2",
                Rule::Cycle,
                "This edge closes a cycle, \"a\" → \"b\" → \"a\", and a graph has none.",
            ),
        ),
    ];
    let packs = projects::lock_file(&[pack()]);
    for (document, fault) in faults {
        let refused = checked_beside(&document, &packs).unwrap_err();
        assert_eq!(refused, [fault]);
    }
    let mended = of("ask>a b>a tell>b a>n tell>n", Some("all_success"));
    assert_eq!(checked(&mended).err(), None);
}

/// That two triggers lead to a node, and that a process is led into a region where it may not stand,
/// are each judged on the edges that say so, whatever else of the document was not read.
///
/// Scenario: a document that holds a node of a kind that this build does not check, in which the
/// triggers `start` and `again` lead to `n`, which joins by `all_success`; and one that holds such a
/// node, in which the receive `ask` leads to `pack`, whose port `boxed` emits more than once.
///
/// Expected behavior:
/// - each is refused for the node that is not checked and for what the edges lead to.
#[test]
fn two_triggers_and_a_process_in_a_region_are_judged_whatever_was_not_read() {
    let map = json!({"id": "each", "kind": "map@1"});
    let document = of("start>n again>n start>a a>b", Some("all_success"));
    let document = with(
        &document,
        &[("/nodes/5", map), ("/edges/4", edge("b", "each"))],
    );
    let [join, kind] = found_of(&document).try_into().unwrap();
    assert_eq!((join.0.as_str(), join.1), ("/nodes/1/join", Rule::NotOneOf));
    assert!(
        join.2
            .starts_with("Edges from the triggers \"start\", \"again\" ")
    );
    assert_eq!(kind, not_checked());

    let map = json!({"id": "each", "kind": "map@1"});
    let pack_node = json!({"id": "pack", "kind": "shop.pack@1", "with": {"order_id": "o1"}});
    let document = of("ask>n tell>n start>a", Some("any_success"));
    let document = with(
        &document,
        &[
            ("/nodes/5", map),
            ("/edges/3", edge("a", "each")),
            ("/nodes/6", pack_node),
            ("/edges/4", edge("ask", "pack")),
        ],
    );
    let refused = checked_beside(&document, &projects::lock_file(&[pack()])).unwrap_err();
    assert_eq!(refused, [not_checked(), led_in("/edges/4/to")]);
}

/// Two edges of one trigger come from one trigger, by whichever of its ports each leaves, and are
/// read under the root tag alike (foundations §2.1).
///
/// Scenario: a start that says `on_error: continue` leads to `n` by `main` and by `error`; `n` joins by
/// `all_success`, by `all_failed`, and by `all_success` with a receive before it too. Then the second
/// edge leaves by `mian`, by a number, and by `error` where the start does not say `continue`.
///
/// Expected behavior:
/// - each of the first three is a graph;
/// - each of the others is refused at the port of the second edge alone.
#[test]
fn two_edges_of_one_trigger_are_of_one_trigger() {
    let by_error = json!({"from": "start", "port": "error", "to": "n"});
    let continues = ("/nodes/0/on_error", json!("continue"));
    for (edges, join, at) in [
        ("start>n", "all_success", "/edges/1"),
        ("start>n", "all_failed", "/edges/1"),
        ("start>n ask>n", "all_success", "/edges/2"),
    ] {
        let document = of(edges, Some(join));
        let document = with(&document, &[continues.clone(), (at, by_error.clone())]);
        assert_eq!(found_of(&document), [], "{edges}, by {join}");
    }
    let unknown = "The node it leaves has no port \"mian\", and its ports are \"main\", \"error\".";
    let name = "This is not a name, which is 1 to 63 of letters, digits, `_` and `-`.";
    let silent = "The node it leaves does not say \"on_error\": \"continue\", and only a node that \
                  says so has an edge on its port \"error\".";
    for (port, rule, says) in [
        (json!("mian"), Rule::UnknownReference, unknown),
        (json!(7), Rule::NotAName, name),
        (json!("error"), Rule::ErrorEdgeWithoutContinue, silent),
    ] {
        let second = json!({"from": "start", "port": port, "to": "n"});
        let document = of("start>n", Some("all_success"));
        let document = with(&document, &[("/edges/1", second)]);
        let expected = [found("/edges/1/port", rule, says)];
        assert_eq!(found_of(&document), expected, "{port}");
    }
}

/// An edge that is refused as an edge into a trigger is no in-edge of it, so nothing is said of a join
/// that the trigger states (document §7, 5).
///
/// Scenario: a trigger `n`, which joins by `all_success`, is entered from the triggers `start` and
/// `again`; and from the receives `ask` and `tell`.
///
/// Expected behavior:
/// - each edge is refused at its `to`, and the join is not.
#[test]
fn a_trigger_s_join_is_judged_by_no_edge_that_enters_it() {
    let says = "The node \"n\" is a trigger, and no edge enters a trigger.";
    for (edges, place) in [("start>n again>n", 1), ("ask>n tell>n", 2)] {
        let document = of(edges, None);
        let at = format!("/nodes/{place}");
        let trigger = json!({"id": "n", "kind": "on_start@1", "join": "all_success"});
        assert_eq!(
            found_of(&with(&document, &[(&at, trigger)])),
            [
                found("/edges/0/to", Rule::InEdgeNotTaken, says),
                found("/edges/1/to", Rule::InEdgeNotTaken, says)
            ],
            "{edges}"
        );
    }
}
