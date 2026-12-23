// SPDX-License-Identifier: Apache-2.0
//! A kept revision: the revision that a revision's kept texts are, read one way and held to its workflow and its digest, and not checked (deployments §1).

use std::collections::BTreeMap;

use check::{Parsed, digest, named, parse};
use graphs::{Digest, KindAndVersion, KindName, KindVersion};
use serde_json::{Map, Value};

use crate::Kept;
use crate::deploy::asks;
use crate::revision::named_by;

/// The digest of the manifest of each kind of a revision, by the kind's name and then its version, each as text: the order in which what differs names kinds (deployments §6).
pub(crate) type Kinds = BTreeMap<(String, String), Digest>;

/// Returns the key of `kind` at `version` in [`Kinds`].
pub(crate) fn kind_key(kind: &KindName, version: &KindVersion) -> (String, String) {
    (kind.0.clone(), version.0.clone())
}

/// A kept revision: its document and its manifests in the order kept, each as the check's parse read its kept text, so that the check runs on them and each finding keeps its line and its column in that text; and the digest of each manifest by its kind. It is not checked, so it may hold what today's check refuses.
#[derive(Clone, Debug, PartialEq)]
pub struct KeptRevision {
    /// Its document, a JSON object that names its workflow.
    pub(crate) document: Parsed,
    /// Its manifests, in the order kept, each a JSON object.
    pub(crate) manifests: Vec<Parsed>,
    /// The digest of each manifest, by its kind.
    kinds: Kinds,
}

impl Kept {
    /// Returns the revision that its texts are, read by the check's parse and held to its workflow and its digest, and not checked: the one way in which kept texts are read.
    ///
    /// None where its document is not a JSON object that names its workflow, where a manifest is not a JSON object that states a kind and a version, each as a node writes them, states the kind and the version of another, or states a kind that the document does not ask for, as the first stage reads what a document asks for, or where the texts make another digest than the one that it was kept under, worked out as a revision's is (deployments §1): those texts are not what was kept, wherever they are read.
    #[must_use]
    pub fn revision(&self) -> Option<KeptRevision> {
        let document = parse(&self.document, None).ok()?;
        let names = named(&document);
        if !document.value().is_object() || names.name() != Some(&self.workflow) {
            return None;
        }
        let (mut manifests, mut kinds, mut named_as) = (Vec::new(), Kinds::new(), Vec::new());
        for manifest in &self.manifests {
            let manifest = parse(manifest, None).ok()?;
            let value = manifest.value();
            let text = |member: &str| value.get(member).and_then(Value::as_str);
            let kind = text("kind").and_then(KindName::written)?;
            let version = text("version").and_then(KindVersion::written)?;
            let kind_and_version = KindAndVersion::of(&kind, &version);
            if !asks(&names, &kind_and_version) {
                return None;
            }
            named_as.push((kind_and_version, digest(value)));
            if kinds
                .insert(kind_key(&kind, &version), digest(value))
                .is_some()
            {
                return None;
            }
            manifests.push(manifest);
        }
        if named_by(&digest(document.value()), named_as) != self.digest {
            return None;
        }
        Some(KeptRevision {
            document,
            manifests,
            kinds,
        })
    }
}

impl KeptRevision {
    /// Returns its document's members, as what differs compares them.
    pub(crate) fn members(&self) -> impl Iterator<Item = (&String, &Value)> + Clone {
        self.document.value().as_object().into_iter().flatten()
    }

    /// Returns the digest of each of its manifests, by its kind.
    pub(crate) const fn kinds(&self) -> &Kinds {
        &self.kinds
    }

    /// Returns its document and its manifests, in the order kept, each the JSON object that its text holds.
    #[must_use]
    pub fn into_parts(self) -> (Map<String, Value>, Vec<Map<String, Value>>) {
        let object = |parsed: &Parsed| parsed.value().as_object().cloned().unwrap_or_default();
        (
            object(&self.document),
            self.manifests.iter().map(object).collect(),
        )
    }
}
