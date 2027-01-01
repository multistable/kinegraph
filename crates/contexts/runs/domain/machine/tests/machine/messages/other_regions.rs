// SPDX-License-Identifier: Apache-2.0
//! What a join makes, under the tag of an admitted message, of an edge from another region: it reads nothing there, so it is not taken (foundations §2.1).

use runs::Reached;
use serde_json::json;

use super::{after, begun, message, reached_under, tag};
use crate::{graph, succeeded};

/// Under a message's tag, an edge from another receive is not taken, and neither is one from a node of that receive's region alone (foundations §2.1), so a join that needs one edge taken is not satisfied by it (foundations §2.2).
///
/// Scenario: `fork`, a switch whose one guard does not hold, follows a receive `asked`, and `two`, a transform, a receive `other`; by `any_success`, `after_receive` follows `fork` on its port `go` and `other` itself, and `after_node` follows `fork` on `go` and `two`; a wait holds the run open, and a message arrives for `asked`.
///
/// Expected behavior:
/// - under the message's tag `fork` has succeeded with no port active, so the edges on `go` are not taken;
/// - `after_receive` and `after_node` are each skipped there.
#[test]
fn an_edge_from_another_region_is_not_taken_under_a_message_s_tag() {
    let graph = graph(&json!({
        "kinegraph": 1,
        "name": "apart",
        "nodes": [
            {"id": "start", "kind": "on_start@1"},
            {"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}},
            {"id": "asked", "kind": "receive@1", "with": {"name": "nudge"}},
            {"id": "other", "kind": "receive@1", "with": {"name": "ping"}},
            {"id": "fork", "kind": "switch@1", "with": {
                "cases": [{"port": "go", "when": {"op": "exists", "subject": "input.none"}}]
            }},
            {"id": "two", "kind": "transform@1", "with": {"value": 2}},
            {"id": "after_receive", "kind": "transform@1", "join": "any_success", "with": {"value": 3}},
            {"id": "after_node", "kind": "transform@1", "join": "any_success", "with": {"value": 4}}
        ],
        "edges": [
            {"from": "start", "to": "hold"},
            {"from": "asked", "to": "fork"},
            {"from": "other", "to": "two"},
            {"from": "fork", "port": "go", "to": "after_receive"},
            {"from": "other", "to": "after_receive"},
            {"from": "fork", "port": "go", "to": "after_node"},
            {"from": "two", "to": "after_node"}
        ]
    }));
    let nudge = message("m1", "nudge", json!(1));
    let state = after(&graph, &begun(&graph).state, &[nudge]);

    let tag = tag("asked", "m1");
    assert_eq!(reached_under(&state, "fork", &tag), Some(&succeeded(&[])));
    assert_eq!(
        ["after_receive", "after_node"].map(|node| reached_under(&state, node, &tag)),
        [Some(&Reached::Skipped), Some(&Reached::Skipped)]
    );
}
