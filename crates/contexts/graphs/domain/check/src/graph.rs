// SPDX-License-Identifier: Apache-2.0
//! The graph: a document that the check took, which only the check makes (types §1).

mod shape;

use std::collections::BTreeMap;

use graphs::{Digest, Join, KindName, KindVersion, Name, OnError, WorkflowName};
use serde_json::{Map, Value};

use crate::lock::Manifest;

pub use shape::{
    Case, Choice, DurationSeconds, Effect, Expression, Formed, Mode, Retry, Shape, Transform,
    Trigger, Wait,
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
    input_schema: Option<Map<String, Value>>,
    output: Option<Value>,
    nodes: Vec<Node>,
    ids: BTreeMap<Name, usize>,
    edges: Vec<Edge>,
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
    pub(crate) when: Option<Value>,
    pub(crate) on_error: OnError,
    pub(crate) with: Option<Map<String, Value>>,
}

/// An edge of a graph: from a port of one node to another node.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub(crate) from: Name,
    pub(crate) port: Name,
    pub(crate) to: Name,
    pub(crate) when: Option<Value>,
}

impl Graph {
    /// Returns a graph of `nodes` and `edges`, which the check took against `manifests`, of the
    /// document whose digest is `digest`.
    pub(crate) fn new(
        digest: Digest,
        name: WorkflowName,
        input_schema: Option<Map<String, Value>>,
        output: Option<Value>,
        nodes: Vec<Node>,
        edges: Vec<Edge>,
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

    /// Returns the schema of a run's input, as the document writes it, where it writes one.
    #[must_use]
    pub fn input_schema(&self) -> Option<&Map<String, Value>> {
        self.input_schema.as_ref()
    }

    /// Returns what a run that completes returns, as the document writes it, where it writes
    /// it.
    #[must_use]
    pub fn output(&self) -> Option<&Value> {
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
    /// default; of an effect, `main` and then `error` (manifest §3); of any other node, `main`.
    #[must_use]
    pub fn ports(&self) -> &[Name] {
        &self.ports
    }

    /// Returns the node's join: the one that the document states, or `all_success` where it
    /// leaves it out (document §2), which only a node of one in-edge or none may do
    /// (foundations §2.2).
    #[must_use]
    pub fn join(&self) -> Join {
        self.join
    }

    /// Returns the node's own guard, as the document writes it, where it writes one.
    #[must_use]
    pub fn when(&self) -> Option<&Value> {
        self.when.as_ref()
    }

    /// Returns what the node's failure does to its run: what the document states, or
    /// `fail_run` where it leaves it out (document §2).
    #[must_use]
    pub fn on_error(&self) -> OnError {
        self.on_error
    }

    /// Returns the node's configuration, as the document writes it, where it writes one. The
    /// node's [`shape`](Self::shape) is the way to read its work; this reader goes once nothing
    /// reads it.
    #[must_use]
    pub fn with(&self) -> Option<&Map<String, Value>> {
        self.with.as_ref()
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

    /// Returns the edge's guard, as the document writes it, where it writes one.
    #[must_use]
    pub fn when(&self) -> Option<&Value> {
        self.when.as_ref()
    }
}
