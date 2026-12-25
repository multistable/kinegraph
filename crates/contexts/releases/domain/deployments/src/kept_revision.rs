// SPDX-License-Identifier: Apache-2.0
//! A kept revision: the revision that a revision's kept texts are, read one way and held to its workflow and its digest, and not checked (deployments §1); and the one check of a kept revision, beside the manifests that it was kept with.

use std::collections::BTreeMap;

use check::{LockFile, Parsed, check, check_manifest, digest, named, parse};
use graphs::{Digest, Finding, KindAndVersion, KindName, KindVersion};
use serde_json::{Map, Value};

use crate::revision::named_by;
use crate::{Kept, Revision};

/// The digest of the manifest of each kind of a revision, by the kind's name and then its version, each as text: the order in which what differs names kinds (deployments §6).
pub(crate) type Kinds = BTreeMap<(String, String), Digest>;

/// Returns the key of `kind` at `version` in [`Kinds`].
pub(crate) fn kind_key(kind: &KindName, version: &KindVersion) -> (String, String) {
    (kind.0.clone(), version.0.clone())
}

/// A kept revision: its document and its manifests in the order kept, each as the check's parse read its kept text, so that the check runs on them as on a document given; and the digest of each manifest by its kind. It is not checked, so it may hold what today's check refuses.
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
    /// None where its document is not a JSON object that names its workflow, where a manifest is not a JSON object that states a kind and a version, each as a node writes them, or states the kind and the version of another, or where the texts make another digest than the one that it was kept under, worked out as a revision's is (deployments §1): those texts are not what was kept, wherever they are read.
    #[must_use]
    pub fn revision(&self) -> Option<KeptRevision> {
        let document = parse(&self.document, None).ok()?;
        if named(&document).name() != Some(&self.workflow) {
            return None;
        }
        let (mut manifests, mut kinds, mut named_as) = (Vec::new(), Kinds::new(), Vec::new());
        for manifest in &self.manifests {
            let manifest = parse(manifest, None).ok()?;
            let value = manifest.value();
            let text = |member: &str| value.get(member).and_then(Value::as_str);
            let kind = text("kind").and_then(KindName::written)?;
            let version = text("version").and_then(KindVersion::written)?;
            named_as.push((KindAndVersion::of(&kind, &version), digest(value)));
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

/// Why a kept revision is not checked: its texts are not the revision that they were kept as, or the check refuses its document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unchecked {
    /// [`Kept::revision`] does not read its texts, or they pass the check and make another digest than the one that it was kept under: they are not what was kept.
    Astray,
    /// The check refuses its document beside the manifests that it was kept with, by each of its findings, as the check gives them.
    Refused(Vec<Finding>),
}

impl Kept {
    /// Returns the revision that it is, checked by this build's check: read by [`Kept::revision`], the one way in which kept texts are read, and its document checked beside the manifests that it was kept with, of which one that the check refuses now is left out of the lock file, so the document is refused at the node that names its kind. Every kept revision that is checked is checked so: one that a deployment states by its digest, and one that a start or a run's step reads.
    ///
    /// # Errors
    ///
    /// [`Unchecked::Astray`] where [`Kept::revision`] does not read its texts, or where they pass the check and make another digest than the one that it was kept under; and [`Unchecked::Refused`] where the check refuses its document.
    pub fn checked(&self) -> Result<Revision, Unchecked> {
        let KeptRevision {
            document,
            manifests,
            ..
        } = self.revision().ok_or(Unchecked::Astray)?;
        let revision = check(&document, &lock_file(&manifests))
            .map(|graph| Revision::checked(graph, &document))
            .map_err(Unchecked::Refused)?;
        if *revision.digest() == self.digest {
            Ok(revision)
        } else {
            Err(Unchecked::Astray)
        }
    }
}

/// Returns the lock file of the manifests of a kept revision, `manifests`, that the check takes now.
fn lock_file(manifests: &[Parsed]) -> LockFile {
    let taken = (manifests.iter()).filter_map(|manifest| check_manifest(manifest).ok());
    // `Kept::revision` reads each kind and version once, so `LockFile::of` refuses none of a
    // revision that it read. Were it to, the empty lock file stands, and the document is
    // refused at each kind that it names.
    LockFile::of(taken).unwrap_or_else(|_| LockFile::empty())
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
