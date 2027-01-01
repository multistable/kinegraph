// SPDX-License-Identifier: Apache-2.0
//! The receives of a generated document, with what each takes, and the regions of the document, worked out from its edges and not from the graph that the check makes of it, so that a law may lay the machine's regions beside them.

use std::collections::{BTreeMap, BTreeSet};

use graphs::Name;
use proptest::collection::vec;
use proptest::prelude::{Just, Strategy, any, prop_oneof};
use runs::{Firing, State, Tag};
use serde_json::{Value, json};

use super::{Due, Timed};
use crate::messages::tag;

/// A generated receive: its cap where its node says one, and whether it takes an object alone.
pub(super) type Receive = (Option<u32>, bool);

/// Returns the receives of a document: none, or one or two, each with no cap of its own or a cap of 1 or of 2, half of which take an object alone and the others any payload.
pub(super) fn receives() -> impl Strategy<Value = Vec<Receive>> {
    let cap = prop_oneof![1 => Just(None), 1 => Just(Some(1)), 2 => Just(Some(2))];
    prop_oneof![
        1 => Just(Vec::new()),
        2 => vec((cap, any::<bool>()), 1..=2),
    ]
}

/// Returns the node `id` of the receive `receive`, whose name is [`named`]'s.
pub(super) fn node(id: &str, receive: Receive) -> Value {
    let (cap, object) = receive;
    let mut with = json!({"name": named(id)});
    if let Some(cap) = cap {
        with["cap"] = json!(cap);
    }
    if object {
        with["data_schema"] = json!({"type": "object"});
    }
    json!({"id": id, "kind": "receive@1", "with": with})
}

/// Returns the name of the receive whose node is `id`, which is not the node's id, since a message names the receive.
pub(super) fn named(id: &str) -> String {
    format!("ask-{id}")
}

/// The id of the wait that holds a run open for its messages.
pub(super) const OPEN: &str = "open";

/// Returns the node [`OPEN`]: a wait of a day, by `any_success`, since it follows every trigger of its document and a run has one.
pub(super) fn open() -> Value {
    json!({"id": OPEN, "kind": "wait@1", "join": "any_success", "with": {"duration_seconds": 86_400}})
}

/// The regions of a generated document: the nodes that fire under the root tag, and those that fire under the tag of each message that a receive admits, by the receive's node.
#[derive(Clone, Debug)]
pub(crate) struct Regions {
    pub(crate) root: BTreeSet<String>,
    pub(crate) of: BTreeMap<String, BTreeSet<String>>,
}

impl Regions {
    /// Returns the regions of the document whose nodes are `nodes`, of which `receives` are its receives, and whose edges are `edges`: a receive's region is each node that a path of edges from it reaches, and the root region each node that no receive reaches; a receive itself fires under no tag.
    pub(super) fn new(nodes: &[String], receives: &[String], edges: &[Value]) -> Self {
        let of: BTreeMap<String, BTreeSet<String>> = (receives.iter())
            .map(|receive| (receive.clone(), after(receive, edges)))
            .collect();
        let root = (nodes.iter())
            .filter(|node| !receives.contains(node) && !of.values().any(|of| of.contains(*node)))
            .cloned()
            .collect();
        Self { root, of }
    }

    /// Returns the firings that the run of `state` has, by the tokens that its receives emitted: that of each node of the root region under the root tag, and that of each node of a receive's region under the tag of each of the receive's tokens.
    pub(crate) fn firings(&self, state: &State) -> BTreeSet<Firing> {
        let under = |node: &String, tag: Tag| Firing {
            node: Name(node.clone()),
            tag,
        };
        let root = (self.root.iter()).map(|node| under(node, kinegraph_machine::root_tag()));
        let tagged = (state.tokens.iter())
            .filter_map(|token| Some((self.of.get(&token.node.0)?, &token.tag)))
            .flat_map(|(region, tag)| region.iter().map(move |node| under(node, tag.clone())));
        root.chain(tagged).collect()
    }

    /// Returns the firings of `timed`, a node that waits for an occurrence, that a run may have: the one under the root tag, where the node is of the root region, and otherwise one under the tag of each of `messages`, each a receive's node and a message's id, whose receive reaches the node.
    pub(super) fn due(&self, timed: &Timed, messages: &BTreeSet<(String, String)>) -> Vec<Due> {
        let under = |tag: Tag| Due {
            timed: timed.clone(),
            tag,
        };
        if self.root.contains(timed.node()) {
            return vec![under(kinegraph_machine::root_tag())];
        }
        (messages.iter())
            .filter(|(receive, _)| self.of[receive].contains(timed.node()))
            .map(|(receive, id)| under(tag(receive, id)))
            .collect()
    }
}

/// Returns each node that a path of `edges` from `node` reaches.
fn after(node: &str, edges: &[Value]) -> BTreeSet<String> {
    let mut reached = BTreeSet::new();
    let mut next = vec![node.to_owned()];
    while let Some(from) = next.pop() {
        for edge in edges.iter().filter(|edge| edge["from"] == *from) {
            let to = edge["to"].as_str().unwrap().to_owned();
            if reached.insert(to.clone()) {
                next.push(to);
            }
        }
    }
    reached
}
