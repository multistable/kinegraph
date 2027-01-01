// SPDX-License-Identifier: Apache-2.0
//! A message in a run (machine §5.8, foundations §2.1, §2.5): in [`verdicts`], the verdict that each gets and what the state holds after it; in [`regions`], what fires under the tag of one that a receive admits, and what each node reads there; in [`other_regions`], that an edge from another region is not taken there; and, in [`ends`], how a run ends that took messages.

mod ends;
mod other_regions;
mod regions;
mod verdicts;

use graphs::Name;
use kinegraph_machine::Step;
use runs::{
    ArrivalId, Firing, Instant, Message, MessageFor, Occurrence, Reached, Sender, Settled,
    Settlement, State, Tag,
};
use serde_json::{Value, json};

use crate::effects::refund;
use crate::{attempt_settled_under, graph_beside, step};

/// Returns the message `id` for the receive `receive`, which holds `payload`, from the principal `ana`.
pub(crate) fn message(id: &str, receive: &str, payload: Value) -> Occurrence {
    Occurrence::Message(Message {
        id: ArrivalId(id.to_owned()),
        r#for: MessageFor::Receive(Name(receive.to_owned())),
        payload,
        sender: Sender::Principal("ana".to_owned()),
    })
}

/// Returns the tag that the message `id` makes at the receive whose node is `node`: the node, the port `main` and the token's id, which is the arrival's (machine §4).
pub(crate) fn tag(node: &str, id: &str) -> Tag {
    Tag(format!(r#"["{node}","main",["arrival","{id}"]]"#))
}

/// Returns the firing of `node` under `tag`.
fn under(node: &str, tag: &Tag) -> Firing {
    Firing {
        node: Name(node.to_owned()),
        tag: tag.clone(),
    }
}

/// Returns what the firing of `node` under `tag` has reached in the run of `state`, or none where the run has no such firing.
fn reached_under<'s>(state: &'s State, node: &str, tag: &Tag) -> Option<&'s Reached> {
    state.firings.get(&under(node, tag))
}

/// Returns the payload of each token of `node` in the run of `state`, with its tag, in the log's order.
fn emitted_by(state: &State, node: &str) -> Vec<(Tag, Value)> {
    (state.tokens.iter())
        .filter(|token| token.node.0 == node)
        .map(|token| (token.tag.clone(), token.payload.clone()))
        .collect()
}

/// Returns the `attempt_settled` of the first attempt at the job of the firing of `node` under `tag` in the run `r1`, with `settlement`, as a worker gave it.
fn settled_under(node: &str, tag: &Tag, settlement: Settlement) -> Occurrence {
    attempt_settled_under(node, tag, 1, Settled::Given(settlement))
}

/// Returns the state after `occurrences`, each recorded at [`now`](crate::now), of a run of `graph` in the state `state`.
fn after(graph: &check::Graph, state: &State, occurrences: &[Occurrence]) -> State {
    occurrences.iter().fold(state.clone(), |state, occurrence| {
        step(graph, Some(&state), occurrence).unwrap().state
    })
}

/// Returns the instant at which the wait `hold` of [`paying`] is due.
fn due() -> Instant {
    crate::now().later_by(std::time::Duration::from_mins(1))
}

/// Returns the document of a start and a wait of a minute after it, `hold`, which keeps a run open; a receive `asked`, named `nudge`, of messages that hold a text `order` and an integer `cents`; and its region: `told`, a transform of the message's `cents`, `paid`, an effect of `shop.refund` after `told`, which refunds the message's order `told`'s value and tries its work once, and `done`, a transform of what `paid` gave; with `more` nodes and `edges` beside them.
fn paying_document(more: &[Value], edges: &[Value]) -> Value {
    let mut nodes = vec![
        json!({"id": "start", "kind": "on_start@1"}),
        json!({"id": "hold", "kind": "wait@1", "with": {"duration_seconds": 60}}),
        json!({"id": "asked", "kind": "receive@1", "with": {"name": "nudge", "data_schema": {
            "type": "object",
            "properties": {"order": {"type": "string"}, "cents": {"type": "integer"}},
            "required": ["order", "cents"]
        }}}),
        json!({"id": "told", "kind": "transform@1", "with": {"value": {"$expr": "steps.asked.output.cents"}}}),
        json!({"id": "paid", "kind": "shop.refund@1", "retry": {"attempts": 1}, "with": {
            "order_id": {"$expr": "steps.asked.output.order"},
            "cents": {"$expr": "steps.told.output.value"}
        }}),
        json!({"id": "done", "kind": "transform@1", "with": {"value": {"$expr": "steps.paid.output.refund_id"}}}),
    ];
    nodes.extend_from_slice(more);
    let mut all = vec![
        json!({"from": "start", "to": "hold"}),
        json!({"from": "asked", "to": "told"}),
        json!({"from": "told", "to": "paid"}),
        json!({"from": "paid", "to": "done"}),
    ];
    all.extend_from_slice(edges);
    json!({"kinegraph": 1, "name": "paying", "nodes": nodes, "edges": all})
}

/// Returns the graph of [`paying_document`], with `more` nodes and `edges` beside its own.
pub(crate) fn paying(more: &[Value], edges: &[Value]) -> check::Graph {
    graph_beside(&paying_document(more, edges), &[refund()])
}

/// Returns the step that starts a run of `graph` from `start`, with no event.
fn begun(graph: &check::Graph) -> Step {
    step(graph, None, &crate::started("start", json!({}))).unwrap()
}

/// Returns the message `id` for `nudge`, of the order `order` and `cents`.
pub(crate) fn asking(id: &str, order: &str, cents: u32) -> Occurrence {
    message(id, "nudge", json!({"order": order, "cents": cents}))
}

/// Returns the result of a refund whose id is `id`.
fn refunded(id: &str) -> Settlement {
    Settlement::Result(json!({"refund_id": id}))
}
