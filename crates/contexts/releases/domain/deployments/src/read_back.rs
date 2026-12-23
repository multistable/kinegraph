// SPDX-License-Identifier: Apache-2.0
//! A revision kept, read back from its texts and held to its workflow and its digest, and not checked (deployments §1).

use std::collections::BTreeMap;

use check::{digest, named, parse};
use graphs::{Digest, KindAndVersion, KindName, KindVersion};
use serde_json::{Map, Value};

use crate::Kept;
use crate::revision::named_by;

/// A revision kept, read back from its texts and held to its workflow and its digest: its document, and its manifests in the order kept, each a JSON object. The check of a graph is not run on it, so it may hold what today's check refuses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadBack {
    /// Its document.
    pub(crate) document: Map<String, Value>,
    /// Its manifests, in the order kept.
    pub(crate) manifests: Vec<Map<String, Value>>,
    /// The digest of each manifest, by its kind's name and then its version, each as text.
    pub(crate) kinds: BTreeMap<(String, String), Digest>,
}

impl Kept {
    /// Returns the revision that it holds, read back from its texts by the check's parse and held to its workflow and its digest, and not checked.
    ///
    /// None where its document is not a JSON object that names its workflow, where a manifest is not a JSON object that states a kind and a version, each as a node writes them, or states the kind and the version of another, or where the texts make another digest than the one that it was kept under, worked out as a revision's is (deployments §1): those texts are not what was kept.
    #[must_use]
    pub fn read_back(&self) -> Option<ReadBack> {
        let document = parse(&self.document, None).ok()?;
        if named(&document).name() != Some(&self.workflow) {
            return None;
        }
        let (mut manifests, mut kinds, mut named_as) = (Vec::new(), BTreeMap::new(), Vec::new());
        for manifest in &self.manifests {
            let manifest = parse(manifest, None).ok()?;
            let value = manifest.value();
            let text = |member: &str| value.get(member).and_then(Value::as_str);
            let kind = text("kind").and_then(KindName::written)?;
            let version = text("version").and_then(KindVersion::written)?;
            named_as.push((KindAndVersion::of(&kind, &version), digest(value)));
            if kinds.insert((kind.0, version.0), digest(value)).is_some() {
                return None;
            }
            manifests.push(value.as_object()?.clone());
        }
        if named_by(&digest(document.value()), named_as) != self.digest {
            return None;
        }
        Some(ReadBack {
            document: document.value().as_object()?.clone(),
            manifests,
            kinds,
        })
    }
}

impl ReadBack {
    /// Returns its document.
    #[must_use]
    pub fn document(&self) -> &Map<String, Value> {
        &self.document
    }

    /// Returns its manifests, in the order kept.
    #[must_use]
    pub fn manifests(&self) -> &[Map<String, Value>] {
        &self.manifests
    }

    /// Returns its document and its manifests, in the order kept.
    #[must_use]
    pub fn into_parts(self) -> (Map<String, Value>, Vec<Map<String, Value>>) {
        (self.document, self.manifests)
    }
}
