// SPDX-License-Identifier: Apache-2.0
//! The regions of a document's receives, stated once, and what the check refuses by them
//! (foundations §2.1): a join that needs its in-edges to agree on a node where they never do, and,
//! in a region, a node that emits more than once on a port. The graph that the check makes keeps
//! them, and gives them by [`Graph::holding`](crate::Graph::holding).
//!
//! A receive makes a tag for each message that it admits, and its region is every node that a path
//! of edges reaches from it, to the end of the graph. A receive itself, and a node that none
//! reaches, is in the root region, whatever it stands beside: a node that a trigger reaches too is
//! in the receive's region and not in the root region. No other region is opened by an edge that
//! this build checks: a mounted process makes a tag on a port that does not close, and an edge that
//! leaves one is refused as not checked. `all_success` and `all_failed` need every in-edge to read
//! something under one tag, and an in-edge reads:
//!
//! | The in-edge leaves | It is read under |
//! |---|---|
//! | a node of the root region that is no receive | every tag |
//! | a receive | the tags of that receive's messages |
//! | a node of a region | the tags of the messages of each receive whose region holds the node |
//!
//! So the in-edges of a trigger and of one receive agree, and those of two receives do not. Edges
//! that leave two triggers never agree, since a run starts from one and the other's firing is
//! skipped. That is asked of the edges that leave the triggers and of no node after them: a node
//! after the skipped trigger may fire, as one that joins by `all_done` does, and a join after it be
//! satisfied. It is asked of those edges alone, whatever else of the document was not read.
//!
//! A region is read along the edges whose two ends were read, less those that `structure.rs`
//! refuses as edges, and one edge more could only add to it. So a node that is found in a region is
//! in it. That in-edges agree under no tag could be untrue with an edge more, and is judged where
//! every edge's three fields were read and its ends name nodes of the document, every node's kind
//! is checked, no edge leaves a port that does not close, no two nodes share an id, since an edge
//! that names it may be of either, and no edge closes a cycle of several nodes, since any edge of
//! the cycle may be the one that is taken out.

use std::collections::{BTreeMap, BTreeSet};

use graphs::{Join, Name, Rule};

use super::quoted;
use crate::check::{ReadEdge, ReadNode};
use crate::findings::Findings;
use crate::kinds::{Checked, Core};

/// The regions that a document's receives open, by the nodes that they hold.
#[derive(Debug, Default)]
pub(crate) struct Regions<'d> {
    /// The document's receives, each by its node's id.
    receives: BTreeSet<&'d Name>,
    /// Each node that is in a region of a receive, with each receive whose region holds it.
    reached: BTreeMap<&'d Name, BTreeSet<&'d Name>>,
}

impl<'d> Regions<'d> {
    /// Returns the regions of the receives among `ids`, the document's nodes by their ids, along
    /// those of `edges` that `refused` does not name.
    pub(super) fn read(
        ids: &BTreeMap<&'d Name, &'d ReadNode>,
        edges: &'d [ReadEdge],
        refused: &BTreeSet<usize>,
    ) -> Self {
        let receives: BTreeSet<&Name> = (ids.iter())
            .filter(|(_, read)| is(read, Checked::Core(Core::Receive)))
            .map(|(id, _)| *id)
            .collect();
        let mut after: BTreeMap<&Name, Vec<&Name>> = BTreeMap::new();
        for edge in taken(edges, refused) {
            if let (Some(from), Some(to)) = (&edge.from, &edge.to) {
                after.entry(from).or_default().push(to);
            }
        }
        let mut reached: BTreeMap<&Name, BTreeSet<&Name>> = BTreeMap::new();
        for receive in &receives {
            let mut next = vec![*receive];
            while let Some(from) = next.pop() {
                for to in after.get(from).into_iter().flatten() {
                    if reached.entry(*to).or_default().insert(*receive) {
                        next.push(*to);
                    }
                }
            }
        }
        Self { receives, reached }
    }

    /// Returns whether the node `id` is a receive.
    pub(crate) fn receives(&self, id: &Name) -> bool {
        self.receives.contains(id)
    }

    /// Returns the receives whose regions hold the node `id`; none where it is in the root region.
    pub(crate) fn holding(&self, id: &Name) -> Option<&BTreeSet<&'d Name>> {
        self.reached.get(id)
    }

    /// Returns what [`holding`](Self::holding) gives of each node that is in a region, as the graph
    /// keeps it.
    pub(crate) fn kept(&self) -> BTreeMap<Name, BTreeSet<Name>> {
        let receives = |held: &BTreeSet<&Name>| held.iter().copied().cloned().collect();
        (self.reached.iter())
            .map(|(id, held)| ((*id).clone(), receives(held)))
            .collect()
    }

    /// Returns the receives under the tags of whose messages an edge that leaves `from` is read;
    /// none where it is read under every tag.
    fn tagging(&self, from: &Name) -> Option<BTreeSet<&'d Name>> {
        let itself = self
            .receives
            .get(from)
            .map(|receive| BTreeSet::from([*receive]));
        itself.or_else(|| self.holding(from).cloned())
    }

    /// Returns whether edges that leave each of `leaving` are all read under one tag.
    fn agree<'e>(&self, leaving: impl Iterator<Item = &'e Name>) -> bool {
        (leaving.filter_map(|from| self.tagging(from)))
            .reduce(|shared, tagging| shared.intersection(&tagging).copied().collect())
            .is_none_or(|shared| !shared.is_empty())
    }
}

/// Adds a finding of each of `nodes` whose join its in-edges never satisfy, since they agree under
/// no tag, and of each edge that leads a node with a port that emits more than once into one of
/// `regions`: of the document's `edges`, those that `refused` does not name. `closing` names, of
/// those refused, the edges that each close a cycle of several nodes.
pub(super) fn judge(
    findings: &mut Findings,
    nodes: &[ReadNode],
    ids: &BTreeMap<&Name, &ReadNode>,
    edges: &[ReadEdge],
    refused: &BTreeSet<usize>,
    closing: &[usize],
    regions: &Regions<'_>,
) {
    let whole = closing.is_empty() && whole(nodes, ids, edges);
    for read in nodes {
        let (Some(id), Ok(Some(join))) = (&read.id, &read.join) else {
            continue;
        };
        if !needs_agreement(*join) {
            continue;
        }
        let entering = || {
            (taken(edges, refused).filter(|edge| edge.to.as_ref() == Some(id)))
                .filter_map(|edge| edge.from.as_ref())
        };
        let mut triggers: Vec<&Name> = Vec::new();
        for from in entering().filter(|from| ids.get(from).is_some_and(|read| triggered(read))) {
            if !triggers.contains(&from) {
                triggers.push(from);
            }
        }
        let why = if triggers.len() > 1 {
            let triggers: Vec<String> = triggers.into_iter().map(quoted).collect();
            format!(
                "Edges from the triggers {} enter this node, and a run starts from one trigger",
                triggers.join(", ")
            )
        } else if whole && !regions.agree(entering()) {
            "The edges that enter this node come from different receives, and no one message \
             reaches them all"
                .to_owned()
        } else {
            continue;
        };
        let words = Join::ALL.into_iter().filter(|join| !needs_agreement(*join));
        let words: Vec<&str> = words.map(Join::word).collect();
        let message = format!(
            "{why}, so its join \"{}\" is never satisfied: a join here is one of {}.",
            join.word(),
            words.join(", ")
        );
        findings.add(read.at.key("join"), Rule::NotOneOf, message);
    }
    for edge in taken(edges, refused) {
        let (Some(from), Some(to)) = (&edge.from, &edge.to) else {
            continue;
        };
        let manifest = ids.get(to).and_then(|read| read.manifest.as_ref());
        let again = manifest.and_then(|manifest| manifest.emits_again());
        let tagging = regions.tagging(from).unwrap_or_default();
        if let (Some(port), Some(receive)) = (again, tagging.first()) {
            let (to, port, receive) = (quoted(to), quoted(port), quoted(receive));
            let message = format!(
                "This edge leads {to} into the region that the receive {receive} opens, and no node \
                 there emits more than once on one port, as {to} may on {port}."
            );
            findings.add(edge.at.key("to"), Rule::InEdgeNotTaken, message);
        }
    }
}

/// Returns whether `join` is satisfied only where every in-edge reads something, and so needs them
/// to agree under one tag (foundations §2.1).
fn needs_agreement(join: Join) -> bool {
    match join {
        Join::AllSuccess | Join::AllFailed => true,
        Join::NoneFailedMinOneSuccess | Join::AllDone | Join::AnySuccess | Join::AnyFailed => false,
    }
}

/// Returns whether nothing that was not read, or that this build does not check, could add a node to
/// a region: whether every one of `nodes` is checked, no two share an id, and every one of `edges`
/// leaves a port that opens no region but a receive's, and names two nodes of `ids`.
fn whole(nodes: &[ReadNode], ids: &BTreeMap<&Name, &ReadNode>, edges: &[ReadEdge]) -> bool {
    let checked = nodes.iter().all(|read| read.checked.is_some());
    let named = nodes.iter().filter(|read| read.id.is_some()).count();
    let edge = |edge: &ReadEdge| {
        let (Some(from), Some((port, _)), Some(to)) = (&edge.from, &edge.port, &edge.to) else {
            return false;
        };
        let open = |read: &&ReadNode| {
            (read.manifest.as_ref()).is_some_and(|manifest| manifest.leaves_open(port))
        };
        ids.contains_key(to) && ids.get(from).is_some_and(|read| !open(read))
    };
    checked && named == ids.len() && edges.iter().all(edge)
}

/// Returns those of `edges` that `refused` does not name by where they stand.
fn taken<'e>(
    edges: &'e [ReadEdge],
    refused: &BTreeSet<usize>,
) -> impl Iterator<Item = &'e ReadEdge> {
    let taken = (edges.iter().enumerate()).filter(|(index, _)| !refused.contains(index));
    taken.map(|(_, edge)| edge)
}

/// Returns whether the node `read` is of the kind `kind`.
fn is(read: &ReadNode, kind: Checked) -> bool {
    (read.checked.as_ref()).is_some_and(|(checked, _)| *checked == kind)
}

/// Returns whether the node `read` is a trigger.
fn triggered(read: &ReadNode) -> bool {
    (read.checked.as_ref()).is_some_and(|(checked, _)| checked.trigger())
}
