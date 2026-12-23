// SPDX-License-Identifier: Apache-2.0
//! What is live in a space: at most one revision of each workflow (deployments §1, law D2), read from what was kept, and nothing of it checked again.
//!
//! Of a live revision, a deployment needs its workflow, its digest, its document and, for each kind that it names, the digest of that kind's manifest: what differs between it and the revision that takes its place reads no more (deployments §6). So a revision kept is read for those alone: its document is parsed and is an object that names its workflow, each manifest is parsed and gives its kind and its version, each as a node writes them, and its digest, and the digest that the revision was kept under is taken as it is. The check judges neither the document nor the manifests again, since deployments §3 checks only what a deployment states. A text that cannot be read so is the store's fault, [`Unmade::KeptAstray`], and nothing of it is left out, since a manifest left out would differ where nothing does.

use std::collections::BTreeMap;

use check::{digest, named, parse};
use graphs::{Digest, KindName, KindVersion, WorkflowName};
use serde_json::{Map, Value};

use crate::deploy::astray;
use crate::{Kept, Revision, Unmade};

/// What is live in a space: the live revision of each workflow that has one, by the workflow's name. A workflow that has none is not in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Live {
    /// Each live revision, by its workflow's name.
    revisions: BTreeMap<String, LiveRevision>,
}

/// A live revision, as a deployment reads it: its workflow, the digest that names it, its document, and the digest of the manifest of each kind that it names, by the kind's name and then its version. Nothing of it is checked again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveRevision {
    /// The workflow whose live revision it is.
    workflow: WorkflowName,
    /// The digest that names it.
    digest: Digest,
    /// Its document.
    document: Map<String, Value>,
    /// The digest of the manifest of each kind that it names, by the kind's name and then its version, each as text.
    kinds: BTreeMap<(String, String), Digest>,
}

impl Live {
    /// Returns what is live where `revisions` are: of two revisions of one workflow, the later given stands, so a workflow has one at most.
    pub fn new(revisions: impl IntoIterator<Item = Revision>) -> Self {
        let mut live = Self::default();
        for revision in revisions {
            live.insert(&revision);
        }
        live
    }

    /// Returns what is live where the revisions kept as `kept` are, each read from its texts and none checked again; of two of one workflow, the later given stands.
    ///
    /// # Errors
    ///
    /// [`Unmade::KeptAstray`], of the first of `kept` that cannot be read: a document that is not a JSON object or does not name its workflow, or a manifest that is not JSON, that states no kind or no version in its form, or whose kind and version another manifest of the revision states too. Never [`Unmade::Refused`]: what is live is not judged.
    pub fn read<'k>(kept: impl IntoIterator<Item = &'k Kept>) -> Result<Self, Unmade> {
        let mut live = Self::default();
        for kept in kept {
            let revision = LiveRevision::read(kept).ok_or_else(|| astray(kept))?;
            live.revisions
                .insert(revision.workflow.as_str().to_owned(), revision);
        }
        Ok(live)
    }

    /// Returns the live revision of `workflow`, or none where it has none.
    #[must_use]
    pub fn revision(&self, workflow: &WorkflowName) -> Option<&LiveRevision> {
        self.revisions.get(workflow.as_str())
    }

    /// Returns the live revisions, in the order of their workflows' names as text.
    pub fn revisions(&self) -> impl Iterator<Item = &LiveRevision> {
        self.revisions.values()
    }

    /// Makes `revision` the live revision of its workflow.
    pub(crate) fn insert(&mut self, revision: &Revision) {
        self.revisions.insert(
            revision.workflow().as_str().to_owned(),
            LiveRevision::of(revision),
        );
    }
}

impl LiveRevision {
    /// Returns the live revision that `revision` is, once it is live.
    pub(crate) fn of(revision: &Revision) -> Self {
        Self {
            workflow: revision.workflow().clone(),
            digest: revision.digest().clone(),
            document: revision.document().clone(),
            kinds: (revision.graph().manifests().iter())
                .map(|manifest| {
                    (
                        (manifest.kind().0.clone(), manifest.version().0.clone()),
                        manifest.digest().clone(),
                    )
                })
                .collect(),
        }
    }

    /// Returns the live revision that `kept` holds, read and not checked; none where a text cannot be read for it.
    fn read(kept: &Kept) -> Option<Self> {
        let document = parse(&kept.document, None).ok()?;
        if named(&document).name() != Some(&kept.workflow) {
            return None;
        }
        let mut kinds = BTreeMap::new();
        for manifest in &kept.manifests {
            let manifest = parse(manifest, None).ok()?;
            let value = manifest.value();
            let text = |member: &str| value.get(member).and_then(Value::as_str);
            let kind = text("kind").and_then(KindName::written)?;
            let version = text("version").and_then(KindVersion::written)?;
            if kinds.insert((kind.0, version.0), digest(value)).is_some() {
                return None;
            }
        }
        Some(Self {
            workflow: kept.workflow.clone(),
            digest: kept.digest.clone(),
            document: document.value().as_object()?.clone(),
            kinds,
        })
    }

    /// Returns the workflow whose live revision it is.
    #[must_use]
    pub fn workflow(&self) -> &WorkflowName {
        &self.workflow
    }

    /// Returns the digest that names it.
    #[must_use]
    pub fn digest(&self) -> &Digest {
        &self.digest
    }

    /// Returns its document.
    pub(crate) fn document(&self) -> &Map<String, Value> {
        &self.document
    }

    /// Returns the digest of the manifest of each kind that it names, by the kind's name and then its version.
    pub(crate) fn kinds(&self) -> &BTreeMap<(String, String), Digest> {
        &self.kinds
    }
}
