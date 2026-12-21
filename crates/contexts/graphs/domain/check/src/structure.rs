// SPDX-License-Identifier: Apache-2.0
//! What the check refuses of a document's structure: ids, edges, ports and triggers (document
//! §7, 2 to 6), and a switch's port that leads nowhere (kinds §9, 2).
//!
//! A judgment is made only where what it reads was read: an edge that leaves a node whose kind
//! this build does not check is judged by no port of that node, and no node is found to have
//! no in-edge while an edge's ends are unread.

use std::collections::{BTreeMap, BTreeSet};

use graphs::Name;
use pointer::Pointer;
use serde_json::Value;

use crate::check::{ReadEdge, ReadNode};
use crate::findings::Findings;
use crate::kinds::Core;

/// Adds a finding of each fault of structure in `nodes` and `edges`, each where it was read as
/// a list.
pub(crate) fn judge(
    findings: &mut Findings,
    nodes: Option<&[ReadNode]>,
    edges: Option<&[ReadEdge]>,
) {
    let Some(nodes) = nodes else {
        return;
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
            findings.add(read.at.key("id"), message);
        } else {
            ids.insert(id, read);
        }
    }
    let mut joined = BTreeSet::new();
    for edge in edges.unwrap_or_default() {
        ends(findings, &ids, edge);
        let (Some(from), Some((port, _)), Some(to)) = (&edge.from, &edge.port, &edge.to) else {
            continue;
        };
        if !joined.insert((from, port, to)) {
            let (from, port, to) = (quoted(from), quoted(port), quoted(to));
            let message = format!(
                "Another edge leaves the port {port} of {from} for {to}, and no two edges share all three."
            );
            findings.add(edge.at.clone(), message);
        }
        if from == to {
            let message = format!(
                "This edge leaves and enters {}, and an edge enters another node than it leaves.",
                quoted(from)
            );
            findings.add(edge.at.clone(), message);
        }
        if let Some((Core::OnStart, _)) = ids.get(to).and_then(|read| read.core.as_ref()) {
            let message = format!(
                "The node {} is a trigger, and no edge enters a trigger.",
                quoted(to)
            );
            findings.add(edge.at.key("to"), message);
        }
    }
    let read_whole = edges.filter(|edges| {
        edges
            .iter()
            .all(|edge| edge.from.is_some() && edge.port.is_some() && edge.to.is_some())
    });
    if let Some(edges) = read_whole {
        entered(findings, nodes, edges);
        cycles(findings, nodes, edges);
    }
    let checked = nodes.iter().all(|read| read.core.is_some());
    let trigger = nodes
        .iter()
        .any(|read| matches!(read.core, Some((Core::OnStart, _))));
    if checked && !trigger && !nodes.is_empty() {
        let message = "The document holds no trigger, and a run starts from one.";
        findings.add(Pointer::root().key("nodes"), message.to_owned());
    }
}

/// Adds a finding of each end of `edge` that names no node of the document, and of the port
/// that it leaves where its node, of a kind that this build checks, has none of that name
/// (document §7, 3 and 4).
fn ends(findings: &mut Findings, ids: &BTreeMap<&Name, &ReadNode>, edge: &ReadEdge) {
    for (end, id) in [("from", &edge.from), ("to", &edge.to)] {
        let Some(id) = id.as_ref().filter(|id| !ids.contains_key(id)) else {
            continue;
        };
        let message = format!("The document holds no node {}.", quoted(id));
        findings.add(edge.at.key(end), message);
    }
    let from = edge.from.as_ref().and_then(|from| ids.get(from));
    let ports = from
        .and_then(|read| read.core.as_ref())
        .and_then(|(_, ports)| ports.as_ref());
    let (Some(ports), Some((port, at))) = (ports, &edge.port) else {
        return;
    };
    if ports.iter().all(|(named, _)| named != port) {
        let listed: Vec<String> = ports.iter().map(|(named, _)| quoted(named)).collect();
        let (port, listed) = (quoted(port), listed.join(", "));
        let message = format!("The node it leaves has no port {port}, and its ports are {listed}.");
        findings.add(at.clone(), message);
    }
}

/// Adds a finding of each node that is neither a trigger nor a receive and has no in-edge
/// (document §7, 5), and of each port of a switch that no edge leaves (kinds §9, 2). `edges`
/// are each read whole.
fn entered(findings: &mut Findings, nodes: &[ReadNode], edges: &[ReadEdge]) {
    for read in nodes {
        let (Some(id), Some((core, ports))) = (&read.id, &read.core) else {
            continue;
        };
        if *core != Core::OnStart && edges.iter().all(|edge| edge.to.as_ref() != Some(id)) {
            let message =
                "No edge enters this node, and every node but a trigger and a receive has one.";
            findings.add(read.at.clone(), message.to_owned());
        }
        let (Core::Switch, Some(ports)) = (core, ports) else {
            continue;
        };
        for (port, at) in ports {
            let leaves = |edge: &ReadEdge| {
                edge.from.as_ref() == Some(id)
                    && edge.port.as_ref().is_some_and(|(named, _)| named == port)
            };
            if !edges.iter().any(leaves) {
                let message = format!(
                    "No edge leaves the port {}, and every port of a switch leads somewhere.",
                    quoted(port)
                );
                findings.add(at.clone(), message);
            }
        }
    }
}

/// Adds a finding of each edge that closes a cycle (document §7, 3), as a walk from each node
/// in the document's order, along the edges in theirs, meets it: an edge into a node that the
/// walk is still below. `edges` are each read whole.
fn cycles(findings: &mut Findings, nodes: &[ReadNode], edges: &[ReadEdge]) {
    let index: BTreeMap<&Name, usize> = nodes
        .iter()
        .enumerate()
        .filter_map(|(index, read)| read.id.as_ref().map(|id| (id, index)))
        .rev()
        .collect();
    let mut out: Vec<Vec<(usize, &ReadEdge)>> = vec![Vec::new(); nodes.len()];
    for edge in edges {
        let ends = edge.from.as_ref().zip(edge.to.as_ref());
        let Some((from, to)) = ends.filter(|(from, to)| from != to) else {
            continue;
        };
        if let (Some(from), Some(to)) = (index.get(from), index.get(to))
            && let Some(leaving) = out.get_mut(*from)
        {
            leaving.push((*to, edge));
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
                    findings.add(edge.at.clone(), message);
                }
                Some(Walked::Unseen) => {
                    mark(&mut walked, *to, Walked::OnPath);
                    path.push((*to, 0));
                }
                Some(Walked::Done) | None => {}
            }
        }
    }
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
