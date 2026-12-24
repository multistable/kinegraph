// SPDX-License-Identifier: Apache-2.0
//! What differs between two revisions of a workflow, in three lists (deployments §6).

use std::collections::{BTreeMap, BTreeSet};

use check::digest;
use graphs::{Digest, KindAndVersion, KindName, KindVersion, Name};
use releases::Differs;
use serde_json::Value;

use crate::kept_revision::Kinds;

/// Returns what differs between `before` and `after`, two revisions of one workflow, each given as its document's members and the digest of each of its manifests by its kind (deployments §6): each node, by its id, that only one of the two documents has or whose objects differ; each other field of the document that only one has or whose values differ; and each kind, with its version, that only one names or whose manifest differs. Two values differ where their canonical forms do, as their digests say. Each list stands in the order of its names as text, and a kind by its name and then its version.
pub(crate) fn differs<'b, 'a>(
    before: (
        impl Iterator<Item = (&'b String, &'b Value)> + Clone,
        &Kinds,
    ),
    after: (
        impl Iterator<Item = (&'a String, &'a Value)> + Clone,
        &Kinds,
    ),
) -> Differs {
    Differs {
        nodes: differing(&nodes(before.0.clone()), &nodes(after.0.clone()))
            .into_iter()
            .map(Name)
            .collect(),
        fields: differing(&fields(before.0), &fields(after.0)),
        kinds: differing_kinds(before.1, after.1),
    }
}

/// Returns the nodes of a document of `members`, by their ids.
fn nodes<'d>(
    mut members: impl Iterator<Item = (&'d String, &'d Value)>,
) -> BTreeMap<String, Digest> {
    (members
        .find(|(name, _)| name.as_str() == "nodes")
        .and_then(|(_, nodes)| nodes.as_array())
        .into_iter()
        .flatten())
    .filter_map(|node| Some((node.get("id")?.as_str()?.to_owned(), digest(node))))
    .collect()
}

/// Returns the fields other than `nodes` of a document of `members`, by their names.
fn fields<'d>(members: impl Iterator<Item = (&'d String, &'d Value)>) -> BTreeMap<String, Digest> {
    members
        .filter(|(name, _)| name.as_str() != "nodes")
        .map(|(name, value)| (name.clone(), digest(value)))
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
fn differing_kinds(one: &Kinds, other: &Kinds) -> Vec<KindAndVersion> {
    (differing(one, other).into_iter())
        .map(|(kind, version)| KindAndVersion::of(&KindName(kind), &KindVersion(version)))
        .collect()
}
