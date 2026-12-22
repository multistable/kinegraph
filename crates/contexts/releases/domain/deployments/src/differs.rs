// SPDX-License-Identifier: Apache-2.0
//! What differs between two revisions of a workflow, in three lists (deployments §6).

use std::collections::{BTreeMap, BTreeSet};

use check::{Graph, digest};
use graphs::{Digest, KindAndVersion, KindName, KindVersion, Name};
use releases::Differs;
use serde_json::{Map, Value};

use crate::Revision;

/// Returns what differs between `before` and `after`, two revisions of one workflow (deployments §6): each node, by its id, that only one of the two documents has or whose objects differ; each other field of the document that only one has or whose values differ; and each kind, with its version, that only one names or whose manifest differs. Two values differ where their canonical forms do, as their digests say. Each list stands in the order of its names as text, and a kind by its name and then its version.
pub(crate) fn differs(before: &Revision, after: &Revision) -> Differs {
    Differs {
        nodes: differing(&nodes(before.document()), &nodes(after.document()))
            .into_iter()
            .map(Name)
            .collect(),
        fields: differing(&fields(before.document()), &fields(after.document())),
        kinds: differing_kinds(&kinds(before.graph()), &kinds(after.graph())),
    }
}

/// Returns a document's nodes, by their ids.
fn nodes(document: &Map<String, Value>) -> BTreeMap<String, Digest> {
    (document
        .get("nodes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten())
    .filter_map(|node| Some((node.get("id")?.as_str()?.to_owned(), digest(node))))
    .collect()
}

/// Returns a document's fields other than `nodes`, by their names.
fn fields(document: &Map<String, Value>) -> BTreeMap<String, Digest> {
    (document.iter())
        .filter(|(name, _)| name.as_str() != "nodes")
        .map(|(name, value)| (name.clone(), digest(value)))
        .collect()
}

/// Returns the manifests of a graph's kinds, by the kind's name and then its version, each as text: the order of a lock file.
fn kinds(graph: &Graph) -> BTreeMap<(String, String), Digest> {
    (graph.manifests().iter())
        .map(|manifest| {
            (
                (manifest.kind().0.clone(), manifest.version().0.clone()),
                manifest.digest().clone(),
            )
        })
        .collect()
}

/// Returns the keys that only one of `one` and `other` holds, or whose digests differ, in their order.
fn differing<K: Ord + Clone>(one: &BTreeMap<K, Digest>, other: &BTreeMap<K, Digest>) -> Vec<K> {
    let keys: BTreeSet<&K> = one.keys().chain(other.keys()).collect();
    (keys.into_iter())
        .filter(|key| one.get(*key) != other.get(*key))
        .cloned()
        .collect()
}

/// Returns each kind, with its version, that only one of `one` and `other` names or whose manifest differs, written as a node writes it.
fn differing_kinds(
    one: &BTreeMap<(String, String), Digest>,
    other: &BTreeMap<(String, String), Digest>,
) -> Vec<KindAndVersion> {
    (differing(one, other).into_iter())
        .map(|(kind, version)| KindAndVersion::of(&KindName(kind), &KindVersion(version)))
        .collect()
}
