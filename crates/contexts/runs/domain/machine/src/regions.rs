// SPDX-License-Identifier: Apache-2.0
//! The regions of a graph (foundations §2.1): which nodes fire under a tag, and what a node that fires under it reads of another node.
//!
//! A tag's region is worked out from the graph by the port that made the tag, in one place, [`nodes_of`]: the start asks it for the nodes that fire under the root tag, a message's admission for those that fire under the tag that the message made, and what a join or an expression reads under a tag, and the nodes that the output may read, follow from it. Of the ports whose tokens make tags, this build knows a receive's `main`.

use std::collections::BTreeSet;

use check::{Edge, Graph, Node, Shape};
use graphs::Name;
use runs::{Firing, Phase, State, Tag};

use crate::root_tag;

/// Returns the port of `node` whose tokens make tags, or none where it has none: a receive's `main`, for each message that it admits (foundations §2.1). A mounted process that this build carries out has no such port, since each of its ports closes, and a closing emission makes no tag.
pub(crate) fn port_that_makes_tags(node: &Node) -> Option<Name> {
    match node.shape() {
        Shape::Receive(_) => Some(Name::main()),
        Shape::Trigger(_)
        | Shape::Transform(_)
        | Shape::Choice(_)
        | Shape::Wait(_)
        | Shape::Effect(_)
        | Shape::Mounted(_) => None,
    }
}

/// Returns the nodes of the region of a tag by the node whose port made it, `maker`: each node that a path of edges from that port reaches; or, where `maker` is none, as of the root tag, those of the root region, each node that no port of the graph whose tokens make tags reaches, a receive among them (foundations §2.1).
pub(crate) fn nodes_of<'g>(graph: &'g Graph, maker: Option<&Node>) -> BTreeSet<&'g Name> {
    let Some(maker) = maker else {
        let within: BTreeSet<&Name> = (graph.nodes().iter())
            .filter(|node| port_that_makes_tags(node).is_some())
            .flat_map(|node| nodes_of(graph, Some(node)))
            .collect();
        return (graph.nodes().iter().map(Node::id))
            .filter(|id| !within.contains(id))
            .collect();
    };
    let mut reached = BTreeSet::new();
    let mut next: Vec<&Edge> = (port_that_makes_tags(maker).iter())
        .flat_map(|port| graph.out_edges(maker.id(), port))
        .collect();
    while let Some(edge) = next.pop() {
        if reached.insert(edge.to())
            && let Some(node) = graph.node(edge.to())
        {
            next.extend((node.ports().iter()).flat_map(|port| graph.out_edges(node.id(), port)));
        }
    }
    reached
}

/// A tag, with the region whose nodes fire under it.
#[derive(Clone, Debug)]
pub(crate) struct Region<'g> {
    /// The tag.
    tag: Tag,
    /// The node whose port made the tag, or none for the root tag.
    maker: Option<&'g Name>,
    /// The nodes of the tag's region.
    nodes: BTreeSet<&'g Name>,
    /// The nodes of the root region.
    root: BTreeSet<&'g Name>,
}

/// What a node reads of another under a tag, by the port that the edge between them leaves (foundations §2.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReadUnder {
    /// The token that made the tag, of the node whose port made it.
    Token,
    /// The firing named: the one of a node of the root region, which is read under every tag, or that of a node of the tag's region under the same tag.
    Firing(Firing),
    /// Nothing: of a node whose port made another tag, or of a node of another region alone.
    Nothing,
}

impl<'g> Region<'g> {
    /// Returns the root tag with the root region of `graph`.
    pub(crate) fn root(graph: &'g Graph) -> Self {
        let root = nodes_of(graph, None);
        Self {
            tag: root_tag(),
            maker: None,
            nodes: root.clone(),
            root,
        }
    }

    /// Returns `tag`, which a token on the port of `maker` made, with the region that the port opens in `graph`.
    pub(crate) fn made_by(graph: &'g Graph, maker: &'g Node, tag: Tag) -> Self {
        Self {
            tag,
            maker: Some(maker.id()),
            nodes: nodes_of(graph, Some(maker)),
            root: nodes_of(graph, None),
        }
    }

    /// Returns the ids of the nodes that fire under the tag, a receive of the root region, which has no firing, among them.
    pub(crate) fn nodes(&self) -> impl Iterator<Item = &'g Name> {
        self.nodes.iter().copied()
    }

    /// Returns the firing of `node` under the tag.
    pub(crate) fn firing(&self, node: &Name) -> Firing {
        Firing {
            node: node.clone(),
            tag: self.tag.clone(),
        }
    }

    /// Returns what a node that fires under the tag reads of `node`, a node of `graph`, by the four rules of foundations §2.1.
    pub(crate) fn read(&self, node: &Node) -> ReadUnder {
        let id = node.id();
        if port_that_makes_tags(node).is_some() {
            return if self.maker == Some(id) {
                ReadUnder::Token
            } else {
                ReadUnder::Nothing
            };
        }
        if self.root.contains(id) {
            ReadUnder::Firing(Firing {
                node: id.clone(),
                tag: root_tag(),
            })
        } else if self.nodes.contains(id) {
            ReadUnder::Firing(self.firing(id))
        } else {
            ReadUnder::Nothing
        }
    }
}

/// Returns each tag that a token of the run of `state` made and under which a firing is pending, with its region, in the order in which a step fires what it starts under tags (foundations §2.4): by the node whose port made them, in the order in which each such node first made a tag, then in the order in which the port's tokens were taken.
pub(crate) fn pending<'g>(graph: &'g Graph, state: &State) -> Vec<Region<'g>> {
    let root = root_tag();
    let waiting: BTreeSet<&Tag> = (state.firings.iter())
        .filter(|(firing, reached)| reached.phase() == Phase::Pending && firing.tag != root)
        .map(|(firing, _)| &firing.tag)
        .collect();
    if waiting.is_empty() {
        return Vec::new();
    }
    let mut made: Vec<(&Node, Vec<&Tag>)> = Vec::new();
    for token in &state.tokens {
        let Some(maker) = (graph.node(&token.node))
            .filter(|node| port_that_makes_tags(node).as_ref() == Some(&token.port))
        else {
            continue;
        };
        match made.iter_mut().find(|(node, _)| node.id() == maker.id()) {
            Some((_, tags)) => tags.push(&token.tag),
            None => made.push((maker, vec![&token.tag])),
        }
    }
    (made.into_iter())
        .flat_map(|(maker, tags)| tags.into_iter().map(move |tag| (maker, tag)))
        .filter(|(_, tag)| waiting.contains(tag))
        .map(|(maker, tag)| Region::made_by(graph, maker, tag.clone()))
        .collect()
}
