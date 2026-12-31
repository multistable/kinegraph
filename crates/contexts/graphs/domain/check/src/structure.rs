// SPDX-License-Identifier: Apache-2.0
//! What the check refuses of a document's structure: ids, edges, ports and triggers (document
//! §7, 2 to 6), an edge on the port `error` of a node that does not say `on_error: continue`
//! (document §7, 7), a node of more than one in-edge that names no join (foundations §2.2), a
//! switch's port that leads nowhere and two receives of one name (kinds §9, 2 and 5), and what a
//! receive's region refuses, as `structure/regions.rs` says; and, as not checked, an edge on a port
//! that does not close.
//!
//! Each judgment waits for what it reads, and for nothing else. An edge that leaves and enters
//! one node, and one that enters a trigger or a receive, are judged on the edge's two ends; two
//! edges alike on all three of their fields; two receives of one name on their names. Whether a
//! node has an in-edge is judged where every edge's `to` was read; whether more than one enters it,
//! on the `to`s that were read, since one more could only add to them. Whether a switch's port
//! leads somewhere is judged where every edge's `from` was read and every edge that leaves the
//! switch has its port read. An edge that leaves a node whose kind this build does not check is
//! judged by no port of that node, nor one that leaves a switch whose `cases` is left out, empty or
//! no list, or whose case is no object, or a case's port or the default port no name. An edge on
//! the port `error` is judged where the node that it leaves has said what its failure does. Cycles
//! are looked for along every edge whose two ends were read.
//!
//! The edges that enter a node, counted for its join, are those that this module does not
//! refuse as edges: a second edge of one `from`, `port` and `to`, which would be the same edge,
//! an edge that leaves and enters one node, an edge into a trigger or a receive, and the edge that
//! closes a cycle. So one fault has one finding. An edge whose port is unread is counted.

mod regions;

use std::collections::{BTreeMap, BTreeSet};

use graphs::{Name, OnError, Rule};
use pointer::Pointer;
use serde_json::Value;

use crate::check::{ReadEdge, ReadNode};
use crate::findings::{Findings, no_node};
use crate::kinds::{Checked, Core, Ports};

pub(crate) use regions::Regions;

/// Adds a finding of each fault of structure in `nodes` and `edges`, each where it was read as
/// a list. Returns the regions of the document's receives, by which its output's reads are judged,
/// of what was read: where `edges` is no list, each receive, whose region holds no node, and none
/// where `nodes` is no list.
pub(crate) fn judge<'d>(
    findings: &mut Findings,
    nodes: Option<&'d [ReadNode]>,
    edges: Option<&'d [ReadEdge]>,
) -> Regions<'d> {
    let Some(nodes) = nodes else {
        return Regions::default();
    };
    let mut ids: BTreeMap<&Name, &ReadNode> = BTreeMap::new();
    for read in nodes {
        let Some(id) = &read.id else {
            continue;
        };
        if ids.contains_key(id) {
            let message = format!(
                "Another node has the id {}, and an id names one node.",
                quoted(id)
            );
            findings.add(read.at.key("id"), Rule::StatedTwice, message);
        } else {
            ids.insert(id, read);
        }
    }
    receives(findings, nodes);
    let mut joined = BTreeSet::new();
    let mut refused = BTreeSet::new();
    for (index, edge) in edges.unwrap_or_default().iter().enumerate() {
        ends(findings, &ids, edge);
        if let (Some(from), Some(to)) = (&edge.from, &edge.to)
            && from == to
        {
            refused.insert(index);
            let message = format!(
                "This edge leaves and enters {}, and an edge enters another node than it leaves.",
                quoted(from)
            );
            findings.add(edge.at.clone(), Rule::Cycle, message);
        }
        let to = edge.to.as_ref().and_then(|to| ids.get(to).zip(Some(to)));
        let unentered = to.and_then(|(read, to)| Some((to, read.checked.as_ref()?.0.unentered()?)));
        if let Some((to, what)) = unentered {
            refused.insert(index);
            let to = quoted(to);
            let message = format!("The node {to} is a {what}, and no edge enters a {what}.");
            findings.add(edge.at.key("to"), Rule::InEdgeNotTaken, message);
        }
        let (Some(from), Some((port, _)), Some(to)) = (&edge.from, &edge.port, &edge.to) else {
            continue;
        };
        if !joined.insert((from, port, to)) {
            refused.insert(index);
            let (from, port, to) = (quoted(from), quoted(port), quoted(to));
            let message = format!(
                "Another edge leaves the port {port} of {from} for {to}, and no two edges share all three."
            );
            findings.add(edge.at.clone(), Rule::StatedTwice, message);
        }
    }
    let closing = cycles(findings, nodes, edges.unwrap_or_default());
    refused.extend(&closing);
    let regions = Regions::read(&ids, edges.unwrap_or_default(), &refused);
    if let Some(edges) = edges {
        entered(findings, nodes, edges, &refused);
        regions::judge(findings, nodes, &ids, edges, &refused, &closing, &regions);
    }
    let checked = nodes.iter().all(|read| read.checked.is_some());
    // A run starts from a trigger, whatever other shape takes no in-edge: this asks which shape
    // the node is, and not whether edges enter it.
    let trigger = nodes.iter().any(|read| {
        read.checked
            .as_ref()
            .is_some_and(|(checked, _)| checked.trigger())
    });
    if checked && !trigger && !nodes.is_empty() {
        // The finding has nothing of its own to add to the rule's title: its sentence is the title.
        let message = Rule::NoTrigger.title().to_owned();
        findings.add(Pointer::root().key("nodes"), Rule::NoTrigger, message);
    }
    regions
}

/// Adds a finding of each receive among `nodes` that has the name of one before it, the case of
/// letters ignored (kinds §9, 5), at its name.
fn receives(findings: &mut Findings, nodes: &[ReadNode]) {
    let mut named: BTreeMap<String, &Name> = BTreeMap::new();
    for read in nodes {
        let Some(name) = &read.receives else {
            continue;
        };
        if let Some(before) = named.get(&name.0.to_ascii_lowercase()) {
            let message = format!(
                "Another receive has the name {}, and no two receives share a name, the case of \
                 letters ignored.",
                quoted(before)
            );
            let at = read.at.key("with").key("name");
            findings.add(at, Rule::StatedTwice, message);
        } else {
            named.insert(name.0.to_ascii_lowercase(), name);
        }
    }
}

/// Adds a finding of each end of `edge` that names no node of the document, of the port that it
/// leaves where its node, of a kind that this build checks, has none of that name, of the
/// port `error` where its node does not say `on_error: continue` (document §7, 3, 4 and 7;
/// foundations §2.3), and of a port of a mounted process that does not close, which opens a region
/// (foundations §2.1): of regions, this build judges a receive's alone.
fn ends(findings: &mut Findings, ids: &BTreeMap<&Name, &ReadNode>, edge: &ReadEdge) {
    for (end, id) in [("from", &edge.from), ("to", &edge.to)] {
        let Some(id) = id.as_ref().filter(|id| !ids.contains_key(id)) else {
            continue;
        };
        let (rule, message) = no_node(&id.0);
        findings.add(edge.at.key(end), rule, message);
    }
    let Some(from) = edge.from.as_ref().and_then(|from| ids.get(from)) else {
        return;
    };
    let ports = from.checked.as_ref().and_then(|(_, ports)| ports.as_ref());
    let (Some(ports), Some((port, at))) = (ports, &edge.port) else {
        return;
    };
    if ports.iter().all(|(named, _)| named != port) {
        let listed: Vec<String> = ports.iter().map(|(named, _)| quoted(named)).collect();
        let (port, listed) = (quoted(port), listed.join(", "));
        let message = format!("The node it leaves has no port {port}, and its ports are {listed}.");
        findings.add(at.clone(), Rule::UnknownReference, message);
    } else if *port == Name::error() && from.on_error == Some(OnError::FailRun) {
        let message = "The node it leaves does not say \"on_error\": \"continue\", and only a node \
                       that says so has an edge on its port \"error\".";
        findings.add(
            at.clone(),
            Rule::ErrorEdgeWithoutContinue,
            message.to_owned(),
        );
    } else if (from.manifest.as_ref()).is_some_and(|manifest| manifest.leaves_open(port)) {
        let message = format!(
            "This build does not check an edge that leaves {}, a port that does not close, and so \
             opens a region.",
            quoted(port)
        );
        findings.add(at.clone(), Rule::NotChecked, message);
    }
}

/// Adds a finding of each node that edges enter and that has no in-edge (document §7, 5), where
/// every edge's `to` was read; of each that more than one edge enters, of those that are not
/// `refused` as edges, and that names no join (foundations §2.2); and of each port of a switch
/// that no edge leaves (kinds §9, 2).
fn entered(
    findings: &mut Findings,
    nodes: &[ReadNode],
    edges: &[ReadEdge],
    refused: &BTreeSet<usize>,
) {
    let every_to = edges.iter().all(|edge| edge.to.is_some());
    for read in nodes {
        let (Some(id), Some((checked, ports))) = (&read.id, &read.checked) else {
            continue;
        };
        let entering = edges.iter().filter(|edge| edge.to.as_ref() == Some(id));
        if every_to && checked.unentered().is_none() && entering.count() == 0 {
            let message = "No edge enters this node, and every node but a trigger and a receive \
                           has one.";
            findings.add(read.at.clone(), Rule::NoInEdge, message.to_owned());
        }
        let counted = edges
            .iter()
            .enumerate()
            .filter(|(index, edge)| edge.to.as_ref() == Some(id) && !refused.contains(index))
            .count();
        if counted > 1 && matches!(read.join, Ok(None)) {
            let message = "More than one edge enters this node, and such a node names its join.";
            findings.add(read.at.clone(), Rule::FieldNotStated, message.to_owned());
        }
        match checked {
            Checked::Core(Core::Switch) => leads(findings, id, ports.as_ref(), edges),
            Checked::Core(Core::OnStart | Core::Transform | Core::Wait | Core::Receive)
            | Checked::Effect
            | Checked::Mounted => {}
        }
    }
}

/// Adds a finding of each of `ports`, of the switch `id`, where they were read, that a case or
/// `default_port` names, and that no edge leaves (kinds §9, 2): where every edge's `from` was
/// read, and every edge that leaves the switch has its port read. `error` is no such port.
fn leads(findings: &mut Findings, id: &Name, ports: Option<&Ports>, edges: &[ReadEdge]) {
    let Some(ports) = ports else {
        return;
    };
    if edges.iter().any(|edge| edge.from.is_none()) {
        return;
    }
    let leaving: Vec<&ReadEdge> = edges
        .iter()
        .filter(|edge| edge.from.as_ref() == Some(id))
        .collect();
    if leaving.iter().any(|edge| edge.port.is_none()) {
        return;
    }
    for (port, at) in ports.iter().filter(|(port, _)| *port != Name::error()) {
        let leaves = |edge: &&ReadEdge| edge.port.as_ref().is_some_and(|(named, _)| named == port);
        if !leaving.iter().any(leaves) {
            let message = format!(
                "No edge leaves the port {}, and every port that a switch's case or default names \
                 leads somewhere.",
                quoted(port)
            );
            findings.add(at.clone(), Rule::NoOutEdge, message);
        }
    }
}

/// Adds a finding of each edge that closes a cycle (document §7, 3), as a walk from each node
/// in the document's order, along the edges in theirs, meets it: an edge into a node that the
/// walk is still below. An edge whose end is unread is not walked. Returns those edges, each by
/// where it stands among `edges`.
fn cycles(findings: &mut Findings, nodes: &[ReadNode], edges: &[ReadEdge]) -> Vec<usize> {
    let index: BTreeMap<&Name, usize> = nodes
        .iter()
        .enumerate()
        .filter_map(|(index, read)| read.id.as_ref().map(|id| (id, index)))
        .rev()
        .collect();
    let mut out: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nodes.len()];
    let mut closing = Vec::new();
    for (at, edge) in edges.iter().enumerate() {
        let ends = edge.from.as_ref().zip(edge.to.as_ref());
        let Some((from, to)) = ends.filter(|(from, to)| from != to) else {
            continue;
        };
        if let (Some(from), Some(to)) = (index.get(from), index.get(to))
            && let Some(leaving) = out.get_mut(*from)
        {
            leaving.push((*to, at));
        }
    }
    let mut walked = vec![Walked::Unseen; nodes.len()];
    for start in 0..nodes.len() {
        if walked.get(start) != Some(&Walked::Unseen) {
            continue;
        }
        let mut path: Vec<(usize, usize)> = vec![(start, 0)];
        mark(&mut walked, start, Walked::OnPath);
        while let Some((node, next)) = path.last_mut() {
            let (node, taken) = (*node, *next);
            *next += 1;
            let Some((to, edge)) = out.get(node).and_then(|leaving| leaving.get(taken)) else {
                mark(&mut walked, node, Walked::Done);
                path.pop();
                continue;
            };
            match walked.get(*to) {
                Some(Walked::OnPath) => {
                    let from = path.iter().position(|(on, _)| on == to).unwrap_or_default();
                    let id =
                        |on: &usize| nodes.get(*on).and_then(|read| read.id.as_ref()).map(quoted);
                    let mut through: Vec<String> = path
                        .iter()
                        .skip(from)
                        .filter_map(|(on, _)| id(on))
                        .collect();
                    through.extend(id(to));
                    let through = through.join(" → ");
                    let message =
                        format!("This edge closes a cycle, {through}, and a graph has none.");
                    if let Some(edge) = edges.get(*edge) {
                        findings.add(edge.at.clone(), Rule::Cycle, message);
                    }
                    closing.push(*edge);
                }
                Some(Walked::Unseen) => {
                    mark(&mut walked, *to, Walked::OnPath);
                    path.push((*to, 0));
                }
                Some(Walked::Done) | None => {}
            }
        }
    }
    closing
}

/// Where the walk for cycles is with a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Walked {
    /// Not reached yet.
    Unseen,
    /// On the path that the walk is below.
    OnPath,
    /// Each node after it walked.
    Done,
}

/// Marks the node at `index` as the walk has it.
fn mark(walked: &mut [Walked], index: usize, now: Walked) {
    if let Some(node) = walked.get_mut(index) {
        *node = now;
    }
}

/// Returns a name as JSON writes it, in quotes.
fn quoted(name: &Name) -> String {
    Value::from(name.0.as_str()).to_string()
}
