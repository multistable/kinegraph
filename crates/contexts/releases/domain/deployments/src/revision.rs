// SPDX-License-Identifier: Apache-2.0
//! A revision: a document together with the manifests of the kinds that it names, named by its digest (deployments §1).

use check::{Graph, Parsed, digest};
use graphs::{Digest, KindAndVersion, WorkflowName};
use serde_json::{Map, Value};

use crate::kept_revision::{Kinds, kind_key};

/// A revision of a workflow: a checked graph, with its document, of the canonical form that the check read, and the manifests of the kinds that the document names and that are not kinegraph's own, named by its digest (deployments §1, manifest §5).
///
/// Its digest is the digest of an object with two fields: `document`, the document's digest, and `kinds`, which holds, for each kind that the document names and that is not kinegraph's own, a field named by the kind and its version as a node writes them, whose value is the digest of that kind's manifest; empty where the document names none (deployments §1).
#[derive(Clone, Debug, PartialEq)]
pub struct Revision {
    /// The checked graph, with the manifests of its kinds.
    graph: Graph,
    /// The document given beside the graph: the one that the check read, or one of its canonical form written another way.
    document: Map<String, Value>,
    /// The revision's digest (deployments §1).
    digest: Digest,
}

/// A document given beside a graph is not the one that the check made the graph of: its digest is another, or it is no object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotItsDocument;

impl Revision {
    /// Returns the revision of `graph`, whose document `document` is, as the check read it.
    ///
    /// # Errors
    ///
    /// [`NotItsDocument`] where `document` is not the document that the check made `graph` of: where its digest is not the graph's.
    pub fn new(graph: Graph, document: &Parsed) -> Result<Self, NotItsDocument> {
        if !document.value().is_object() || digest(document.value()) != *graph.digest() {
            return Err(NotItsDocument);
        }
        Ok(Self::checked(graph, document))
    }

    /// Returns the revision of `graph`, which the check made of `document` just now, so that the two need not be compared.
    pub(crate) fn checked(graph: Graph, document: &Parsed) -> Self {
        let kinds = (graph.manifests().iter())
            .map(|manifest| (manifest.kind_and_version(), manifest.digest().clone()));
        Self {
            digest: named_by(graph.digest(), kinds),
            document: document.value().as_object().cloned().unwrap_or_default(),
            graph,
        }
    }

    /// Returns the name of the revision's workflow: the `name` of its document (deployments §1).
    #[must_use]
    pub fn workflow(&self) -> &WorkflowName {
        self.graph.name()
    }

    /// Returns the digest that names the revision (deployments §1).
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    /// Returns the checked graph, with the manifests of its kinds.
    #[must_use]
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Returns the document that was given beside the graph: the one that the check read, or one of its canonical form written another way, as it was given.
    #[must_use]
    pub fn document(&self) -> &Map<String, Value> {
        &self.document
    }

    /// Returns the digest of the manifest of each kind that it names, by its kind, as what differs compares them.
    pub(crate) fn kinds(&self) -> Kinds {
        (self.graph.manifests().iter())
            .map(|manifest| {
                (
                    kind_key(manifest.kind(), manifest.version()),
                    manifest.digest().clone(),
                )
            })
            .collect()
    }
}

/// Returns the digest that names a revision whose document's digest is `document` and whose manifests' digests are `kinds`, each by the kind and its version as a node writes them: the digest of the object of deployments §1, with `document` and `kinds`.
pub(crate) fn named_by(
    document: &Digest,
    kinds: impl IntoIterator<Item = (KindAndVersion, Digest)>,
) -> Digest {
    let kinds: Map<String, Value> = (kinds.into_iter())
        .map(|(kind, manifest)| (kind.0, Value::String(manifest.as_str().to_owned())))
        .collect();
    let mut named = Map::new();
    named.insert(
        "document".to_owned(),
        Value::String(document.as_str().to_owned()),
    );
    named.insert("kinds".to_owned(), Value::Object(kinds));
    digest(&Value::Object(named))
}
