// SPDX-License-Identifier: Apache-2.0
//! The edges of a document by which a reader reaches what it may read: the nodes from which a path
//! of edges leads to it, and of which nodes only the port `error` does (types §2.2, rules 1 and 4).

use std::collections::{BTreeMap, BTreeSet};

use graphs::Name;

use crate::check::{ReadEdge, ReadNode};
use crate::graph::leading;
use crate::kinds::{Checked, Core};

/// The document's edges, where every edge's three fields were read and each edge's ends name
/// nodes of the document: each as its `from`, its port and its `to`; and its nodes that have no
/// port `error`: those of a mounted process, and its receives.
pub(super) struct Links<'d> {
    edges: Vec<(&'d Name, &'d Name, &'d Name)>,
    without_error: BTreeSet<&'d Name>,
}

impl<'d> Links<'d> {
    /// Returns the links of `nodes` and `edges`, where every edge's three fields were read and each
    /// edge's two ends are among `ids`, the document's nodes; none where one is not.
    pub(super) fn read(
        ids: &BTreeSet<&Name>,
        nodes: &'d [ReadNode],
        edges: &'d [ReadEdge],
    ) -> Option<Self> {
        let edges: Vec<(&Name, &Name, &Name)> = edges
            .iter()
            .map(|edge| {
                Some((
                    edge.from.as_ref()?,
                    &edge.port.as_ref()?.0,
                    edge.to.as_ref()?,
                ))
            })
            .collect::<Option<_>>()?;
        let known = (edges.iter()).all(|(from, _, to)| ids.contains(from) && ids.contains(to));
        let without_error = nodes.iter().filter(|read| {
            read.checked.as_ref().is_some_and(|(checked, _)| {
                [Checked::Mounted, Checked::Core(Core::Receive)].contains(checked)
            })
        });
        let without_error = without_error.filter_map(|read| read.id.as_ref()).collect();
        known.then_some(Self {
            edges,
            without_error,
        })
    }

    /// Returns the nodes that a reader at `last` may read, each with whether only its port `error`
    /// leads to the reader. Of a node's reader, `last` is the node, and `through` none: each node
    /// that [`leading`] gives. Of an edge's, `last` is the node that it leaves and
    /// `through` its port: that node, read through the port alone, and each node from which a path
    /// leads to it.
    pub(super) fn readable(
        &self,
        last: &'d Name,
        through: Option<&Name>,
    ) -> BTreeMap<&'d Name, bool> {
        let mut nodes: BTreeMap<&Name, bool> = (leading(&self.edges, last).into_iter())
            .map(|(node, ports)| (node, ports.iter().all(|port| self.silent(node, port))))
            .collect();
        if let Some(port) = through {
            nodes.insert(last, self.silent(last, port));
        }
        nodes
    }

    /// Returns whether `port` is the port `error` of the node `from`, on which nothing is emitted.
    fn silent(&self, from: &Name, port: &Name) -> bool {
        *port == Name::error() && !self.without_error.contains(from)
    }
}
