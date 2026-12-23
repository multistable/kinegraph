// SPDX-License-Identifier: Apache-2.0
//! What is live in a space: at most one revision of each workflow (deployments §1, law D2), each by its workflow and its digest, and, for one read back from what was kept, its texts, unread.
//!
//! What a deployment needs of a live revision is its workflow and its digest, and, of one that a revision stated takes the place of, what differs between the two: its document and, for each kind that it names, the digest of that kind's manifest (deployments §6). The check judges none of it again, since the second stage checks only what a deployment states, and this build does not judge the third, which judges what a deployment would leave and will read more of what is live when the check takes it. So a revision kept is read only where a deployment replaces it, by [`make`](crate::make): its document is parsed and is an object that names its workflow, each manifest is parsed and gives its kind and its version, each as a node writes them, and its digest; and the document and the manifests must make the digest that it was kept under, worked out as a revision's is (deployments §1), with no check. Texts that cannot be read so, or that make another digest, are not what was kept, so they are [`Unmade::KeptAstray`]: what mends them is the store or the build, never another deployment.

use std::collections::BTreeMap;

use check::{digest, named, parse};
use graphs::{Digest, KindAndVersion, KindName, KindVersion, WorkflowName};
use serde_json::{Map, Value};

use crate::deploy::astray;
use crate::revision::named_by;
use crate::{Kept, Revision, Unmade};

/// What is live in a space: the live revision of each workflow that has one, by the workflow's name. A workflow that has none is not in it. Two are equal where each workflow has the revision of one digest in both, however each was given.
#[derive(Clone, Debug, Default)]
pub struct Live {
    /// Each live revision, by its workflow's name.
    revisions: BTreeMap<String, Held>,
}

/// A live revision, as [`Live`] holds it: one that a deployment made live, or one kept, as its texts, unread.
#[derive(Clone, Debug)]
pub(crate) enum Held {
    /// A revision that a deployment made live, as the check made it, boxed, since it holds far more than a revision kept.
    Made(Box<Revision>),
    /// A revision as it was kept, whose texts are read only where a deployment replaces it.
    Kept(Kept),
}

/// A revision as what differs compares it (deployments §6): its document, and the digest of the manifest of each kind that it names, by the kind's name and then its version, each as text.
pub(crate) struct Compared {
    /// Its document.
    pub(crate) document: Map<String, Value>,
    /// The digest of the manifest of each kind that it names, by the kind's name and then its version.
    pub(crate) kinds: BTreeMap<(String, String), Digest>,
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

    /// Returns what is live where the revisions kept as `kept` are, each held as its texts and none read; of two of one workflow, the later given stands, so a workflow has one at most.
    pub fn read<'k>(kept: impl IntoIterator<Item = &'k Kept>) -> Self {
        let mut live = Self::default();
        for kept in kept {
            live.revisions
                .insert(kept.workflow.as_str().to_owned(), Held::Kept(kept.clone()));
        }
        live
    }

    /// Returns the digest of the live revision of `workflow`, or none where it has none.
    #[must_use]
    pub fn digest(&self, workflow: &WorkflowName) -> Option<&Digest> {
        self.revisions.get(workflow.as_str()).map(Held::digest)
    }

    /// Returns each workflow that has a live revision, with that revision's digest, in the order of their names as text.
    pub fn revisions(&self) -> impl Iterator<Item = (&WorkflowName, &Digest)> {
        (self.revisions.values()).map(|held| (held.workflow(), held.digest()))
    }

    /// Returns the live revision of `workflow`, as it is held, or none where it has none.
    pub(crate) fn held(&self, workflow: &WorkflowName) -> Option<&Held> {
        self.revisions.get(workflow.as_str())
    }

    /// Makes `revision` the live revision of its workflow.
    pub(crate) fn insert(&mut self, revision: &Revision) {
        self.revisions.insert(
            revision.workflow().as_str().to_owned(),
            Held::Made(Box::new(revision.clone())),
        );
    }
}

impl PartialEq for Live {
    fn eq(&self, other: &Self) -> bool {
        self.revisions().eq(other.revisions())
    }
}

impl Eq for Live {}

impl Held {
    /// Returns the workflow whose live revision it is.
    fn workflow(&self) -> &WorkflowName {
        match self {
            Self::Made(revision) => revision.workflow(),
            Self::Kept(kept) => &kept.workflow,
        }
    }

    /// Returns the digest that names it.
    pub(crate) fn digest(&self) -> &Digest {
        match self {
            Self::Made(revision) => revision.digest(),
            Self::Kept(kept) => &kept.digest,
        }
    }

    /// Returns it as what differs compares it, its texts read where it was kept.
    ///
    /// # Errors
    ///
    /// [`Unmade::KeptAstray`] of a revision kept whose texts cannot be read so, or make another digest than the one that it was kept under.
    pub(crate) fn compared(&self) -> Result<Compared, Unmade> {
        match self {
            Self::Made(revision) => Ok(Compared::of(revision)),
            Self::Kept(kept) => Compared::read(kept).ok_or_else(|| astray(kept)),
        }
    }
}

impl Compared {
    /// Returns `revision` as what differs compares it.
    pub(crate) fn of(revision: &Revision) -> Self {
        Self {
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

    /// Returns the revision that `kept` holds as what differs compares it, read and not checked; none where its document is not a JSON object that names its workflow, a manifest is not JSON, states no kind or no version in its form, or states the kind and the version of another, or where the texts make another digest than `kept`'s.
    fn read(kept: &Kept) -> Option<Self> {
        let document = parse(&kept.document, None).ok()?;
        if named(&document).name() != Some(&kept.workflow) {
            return None;
        }
        let (mut kinds, mut named_as) = (BTreeMap::new(), Vec::new());
        for manifest in &kept.manifests {
            let manifest = parse(manifest, None).ok()?;
            let value = manifest.value();
            let text = |member: &str| value.get(member).and_then(Value::as_str);
            let kind = text("kind").and_then(KindName::written)?;
            let version = text("version").and_then(KindVersion::written)?;
            named_as.push((KindAndVersion::of(&kind, &version), digest(value)));
            if kinds.insert((kind.0, version.0), digest(value)).is_some() {
                return None;
            }
        }
        if named_by(&digest(document.value()), named_as) != kept.digest {
            return None;
        }
        Some(Self {
            document: document.value().as_object()?.clone(),
            kinds,
        })
    }
}
