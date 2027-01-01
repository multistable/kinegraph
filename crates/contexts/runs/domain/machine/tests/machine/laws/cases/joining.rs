// SPDX-License-Identifier: Apache-2.0
//! How the nodes of a generated document follow one another: which nodes each follows, by which port, and by which join, so that the check takes most of the documents that are drawn.

use std::collections::BTreeSet;

use graphs::Join;
use serde_json::{Value, json};

use super::{HELD, Switch};

/// What a generated document's nodes follow, each node by its place, the triggers' first and then the receives'.
pub(super) struct Following {
    /// How many triggers the document has.
    triggers: usize,
    /// The places of the receives that a path of edges leads from to each node, and of a receive its own.
    receives: Vec<BTreeSet<usize>>,
}

impl Following {
    /// Returns what the nodes follow of a document that has `triggers` triggers and `receives` receives, and no other node.
    pub(super) fn new(triggers: usize, receives: usize) -> Self {
        let none = std::iter::repeat_n(BTreeSet::new(), triggers);
        let own = (triggers..triggers + receives).map(|receive| BTreeSet::from([receive]));
        Self {
            triggers,
            receives: none.chain(own).collect(),
        }
    }

    /// Adds a node, and returns the nodes that it follows and, where they are more than one, its join: those that `read` says, or the one at `place` where it says none, since an edge enters each node that is no trigger and no receive; and the join at `place` of those that its in-edges may satisfy.
    pub(super) fn follow(&mut self, read: &[bool], place: usize) -> (Vec<usize>, Option<Join>) {
        let mut from: Vec<usize> = (read.iter().enumerate())
            .filter(|(_, reads)| **reads)
            .map(|(from, _)| from)
            .collect();
        if from.is_empty() {
            from.push(place % self.receives.len());
        }
        let agree = self.agree(&from);
        let joins: Vec<Join> = (Join::ALL.into_iter())
            .filter(|join| agree || !matches!(join, Join::AllSuccess | Join::AllFailed))
            .collect();
        let receives = from.iter().flat_map(|from| self.receives[*from].clone());
        let receives = receives.collect();
        self.receives.push(receives);
        let join = (from.len() > 1).then(|| joins[place % joins.len()]);
        (from, join)
    }

    /// Returns whether the edges from the nodes at `from` are all read under one tag, as `all_success` and `all_failed` need: no two leave triggers, of which a run has one, and one receive leads to each that a receive leads to (foundations §2.1).
    fn agree(&self, from: &[usize]) -> bool {
        let triggers = from.iter().filter(|from| **from < self.triggers).count();
        let shared = (from.iter().map(|from| self.receives[*from].clone()))
            .filter(|receives| !receives.is_empty())
            .reduce(|shared, receives| &shared & &receives);
        triggers < 2 && shared.is_none_or(|shared| !shared.is_empty())
    }
}

/// Returns the edge from the node at `from` to the node at `me`, whose ids `id` gives: where `from` is a switch, one of `chose`'s, it leaves one of three ports, `p0`, `p1` or `p2`, and where it is a mounted process, one of `held`, one of [`HELD`]'s, by the two places.
pub(super) fn edge(
    chose: &[(usize, Switch, String)],
    held: &[usize],
    id: &impl Fn(usize) -> String,
    from: usize,
    me: usize,
) -> Value {
    let mut edge = json!({"from": id(from), "to": id(me)});
    if chose.iter().any(|(switch, _, _)| *switch == from) {
        edge["port"] = json!(format!("p{}", (from + me) % 3));
    }
    if held.contains(&from) {
        edge["port"] = json!(HELD[(from + me) % HELD.len()]);
    }
    edge
}

/// Returns the ports that the edges `edges` leave the node `node` by, each once, in order.
pub(super) fn ports(edges: &[Value], node: &str) -> Vec<String> {
    let ports: BTreeSet<String> = (edges.iter())
        .filter(|edge| edge["from"] == node)
        .filter_map(|edge| edge["port"].as_str().map(str::to_owned))
        .collect();
    ports.into_iter().collect()
}
