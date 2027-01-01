// SPDX-License-Identifier: Apache-2.0
//! The graph: a document that the check took, which only the check makes (types §1).

mod formed;
pub mod positions;
mod shape;

use std::collections::{BTreeMap, BTreeSet};

use graphs::{Digest, Join, KindName, KindVersion, Name, OnError, WorkflowName};
use validator::Validator;

use crate::lock::Manifest;
use crate::read::Schema;

pub use formed::{Expression, Formed, Guard, Template};
pub(crate) use shape::Failure;
pub use shape::{
    Case, Choice, DurationSeconds, Effect, Manifested, Mode, Mounted, Port, Receive, Retry, Shape,
    Transform, Trigger, Wait,
};

/// A workflow's graph: its document, checked. Only [`check`](crate::check) makes one, so what
/// takes a graph takes nothing that the check did not take (types §1). It is read through its
/// methods: what a value holds may change while how a graph is walked does not. It holds the
/// manifests that it was checked against, those of the kinds that its nodes name, so that no
/// lock file can be paired with it but its own, and its document's digest.
#[derive(Debug, Clone, PartialEq)]
pub struct Graph {
    digest: Digest,
    name: WorkflowName,
    input_schema: Option<Schema>,
    output: Option<Formed>,
    nodes: Vec<Node>,
    ids: BTreeMap<Name, usize>,
    edges: Vec<Edge>,
    holding: BTreeMap<Name, BTreeSet<Name>>,
    manifests: Vec<Manifest>,
}

/// A node of a graph.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub(crate) id: Name,
    pub(crate) kind: KindName,
    pub(crate) version: KindVersion,
    pub(crate) shape: Shape,
    pub(crate) ports: Vec<Name>,
    pub(crate) join: Join,
    pub(crate) when: Option<Guard>,
    pub(crate) on_error: OnError,
}

/// An edge of a graph: from a port of one node to another node.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub(crate) from: Name,
    pub(crate) port: Name,
    pub(crate) to: Name,
    pub(crate) when: Option<Guard>,
}

impl Graph {
    /// Returns a graph of `nodes` and `edges`, which the check took against `manifests`, of the
    /// document whose digest is `digest`. `holding` is each node that is in a region, with the
    /// receives whose regions hold it, as the check worked them out.
    #[expect(
        clippy::too_many_arguments,
        reason = "each is a part of the graph, which the check alone hands over, once and whole"
    )]
    pub(crate) fn new(
        digest: Digest,
        name: WorkflowName,
        input_schema: Option<Schema>,
        output: Option<Formed>,
        nodes: Vec<Node>,
        edges: Vec<Edge>,
        holding: BTreeMap<Name, BTreeSet<Name>>,
        manifests: Vec<Manifest>,
    ) -> Self {
        let ids = nodes
            .iter()
            .enumerate()
            .map(|(index, node)| (node.id.clone(), index))
            .collect();
        Self {
            digest,
            name,
            input_schema,
            output,
            nodes,
            ids,
            edges,
            holding,
            manifests,
        }
    }

    /// Returns the digest of the document, as it was written: the SHA-256 of its canonical form,
    /// in which a field that is left out is not filled in and the order of `nodes` is kept
    /// (document §1).
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    /// Returns the manifests of the kinds that the document names and that are not kinegraph's
    /// own, each once, by kind and then by version, each with its kind, its version and its
    /// digest: those that a revision holds beside the document (deployments §1). A kind and a
    /// version are ordered as text.
    #[must_use]
    pub fn manifests(&self) -> &[Manifest] {
        &self.manifests
    }

    /// Returns the workflow's name.
    #[must_use]
    pub fn name(&self) -> &WorkflowName {
        &self.name
    }

    /// Returns the validator of a run's input, of the `input_schema` that the document writes,
    /// which the check read once, where the document writes one: a run holds its input to it as
    /// it enters (document §5, types §2.5).
    #[must_use]
    pub fn input_validator(&self) -> Option<&Validator> {
        self.input_schema.as_ref().map(Schema::validator)
    }

    /// Returns what a run that completes returns, by its form, where the document writes it: a
    /// position that takes an expression (document §4).
    #[must_use]
    pub fn output(&self) -> Option<&Formed> {
        self.output.as_ref()
    }

    /// Returns the nodes, in the document's order, which is the order of a step's commands
    /// (foundations §2.4).
    #[must_use]
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Returns the node of the id, where the graph holds one.
    #[must_use]
    pub fn node(&self, id: &Name) -> Option<&Node> {
        self.ids.get(id).and_then(|index| self.nodes.get(*index))
    }

    /// Returns the triggers, in the document's order: the nodes of the trigger's shape, from
    /// which a run starts, and not each shape that no edge enters.
    pub fn triggers(&self) -> impl Iterator<Item = &Node> {
        self.nodes
            .iter()
            .filter(|node| matches!(node.shape, Shape::Trigger(_)))
    }

    /// Returns the edges that enter the node of the id, in the document's order. They borrow
    /// the graph alone.
    pub fn in_edges<'g>(&'g self, id: &Name) -> impl Iterator<Item = &'g Edge> + use<'g> {
        let id = id.clone();
        self.edges.iter().filter(move |edge| edge.to == id)
    }

    /// Returns the nodes that the node of the id `reader` may read, each with its ports that lead
    /// to the reader: each node from which a path of edges leads to it (types §2.2, rule 1), with
    /// each of its ports of which an edge enters the reader or another of those nodes (rule 4).
    /// It holds no node where no edge enters the reader, or no node has its id. It holds the nodes
    /// that a node reads and nothing else: not those that the output reads, every node of the root
    /// region by any port, a receive but for what it emitted (document §6, types §2.2), nor a
    /// trigger's mapping, which reads none (document §5); and no source
    /// that is no node, as `input`, `now`, `run`, `space` and a secret are none, so a reader of
    /// one of those does not look for it here.
    #[must_use]
    pub fn readable(&self, reader: &Name) -> BTreeMap<&Name, BTreeSet<&Name>> {
        let edges: Vec<_> = (self.edges.iter())
            .map(|edge| (&edge.from, &edge.port, &edge.to))
            .collect();
        leading(&edges, reader)
    }

    /// Returns the receives whose regions hold the node of the id, each by its node's id, as the
    /// check worked the regions out (foundations §2.1); none where the node is in the root region,
    /// as each receive is, or no node has the id.
    #[must_use]
    pub fn holding(&self, id: &Name) -> Option<&BTreeSet<Name>> {
        self.holding.get(id)
    }

    /// Returns the edges that leave the port of the node of the id, in the document's order.
    /// They borrow the graph alone.
    pub fn out_edges<'g>(
        &'g self,
        id: &Name,
        port: &Name,
    ) -> impl Iterator<Item = &'g Edge> + use<'g> {
        let (id, port) = (id.clone(), port.clone());
        self.edges
            .iter()
            .filter(move |edge| edge.from == id && edge.port == port)
    }
}

/// Returns, of `edges`, each as its `from`, its port and its `to`, the nodes from which a path of
/// edges leads to `reader`, each with its ports of which an edge enters `reader` or another of
/// them: the one statement of what a node's reader may read, by which the check judges a read
/// and a graph gives it ([`Graph::readable`]).
pub(crate) fn leading<'e>(
    edges: &[(&'e Name, &'e Name, &'e Name)],
    reader: &Name,
) -> BTreeMap<&'e Name, BTreeSet<&'e Name>> {
    let mut before = BTreeSet::new();
    let mut next = vec![reader];
    while let Some(id) = next.pop() {
        for (from, _, to) in edges {
            if *to == id && before.insert(*from) {
                next.push(*from);
            }
        }
    }
    let mut nodes: BTreeMap<&Name, BTreeSet<&Name>> = BTreeMap::new();
    for (from, port, to) in edges {
        if before.contains(from) && (*to == reader || before.contains(to)) {
            nodes.entry(*from).or_default().insert(*port);
        }
    }
    nodes
}

impl Node {
    /// Returns the node's id.
    #[must_use]
    pub fn id(&self) -> &Name {
        &self.id
    }

    /// Returns the name of the node's kind.
    #[must_use]
    pub fn kind(&self) -> &KindName {
        &self.kind
    }

    /// Returns the version of the node's kind.
    #[must_use]
    pub fn version(&self) -> &KindVersion {
        &self.version
    }

    /// Returns how the node's work is done, with what the machine reads of it: the way to read
    /// a node's work.
    #[must_use]
    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// Returns the node's ports, each once: of a choice, its cases' in their order, then its
    /// default; of a mounted process, its manifest's, by name; of any other node, `main`; and then,
    /// of a mounted process, `failed`, on which it closes where its work fails (manifest §3), and
    /// of each other node but a receive, `error`, on which nothing is emitted and which is never
    /// active, since such a node settles once (foundations §2.3). A receive has no firing, and
    /// `main` alone (foundations §2.5).
    #[must_use]
    pub fn ports(&self) -> &[Name] {
        &self.ports
    }

    /// Returns the node's join: the one that the document states, or [`Join::LEFT_OUT`] where it
    /// leaves it out (document §2), which a node may where it has one in-edge or none and is no
    /// collect (foundations §2.2). A receive states none, since it has no firing, and nothing reads
    /// what this gives of one.
    #[must_use]
    pub fn join(&self) -> Join {
        self.join
    }

    /// Returns the node's own guard, where the document writes one, which no receive does: an
    /// expression or a predicate.
    #[must_use]
    pub fn when(&self) -> Option<&Guard> {
        self.when.as_ref()
    }

    /// Returns what the node's failure does to its run: what the document states, or
    /// [`OnError::LEFT_OUT`] where it leaves it out (document §2), as every receive does, which has
    /// no firing that could fail.
    #[must_use]
    pub fn on_error(&self) -> OnError {
        self.on_error
    }
}

impl Edge {
    /// Returns the id of the node that the edge leaves.
    #[must_use]
    pub fn from(&self) -> &Name {
        &self.from
    }

    /// Returns the port that the edge leaves: `main` where the document leaves it out.
    #[must_use]
    pub fn port(&self) -> &Name {
        &self.port
    }

    /// Returns the id of the node that the edge enters.
    #[must_use]
    pub fn to(&self) -> &Name {
        &self.to
    }

    /// Returns the edge's guard, where the document writes one: an expression or a predicate.
    #[must_use]
    pub fn when(&self) -> Option<&Guard> {
        self.when.as_ref()
    }
}
