// SPDX-License-Identifier: Apache-2.0
//! What is live in a space: at most one revision of each workflow (deployments §1, law D2), each by its workflow and its digest, and, for one read back from what was kept, its texts, unread.
//!
//! What a deployment needs of a live revision is its workflow and its digest, and, of one that a revision stated takes the place of, what differs between the two: its document and, for each kind that it names, the digest of that kind's manifest (deployments §6). The check judges none of it again, since the second stage checks only what a deployment states, and this build does not judge the third, which judges what a deployment would leave and will read more of what is live when the check takes it. So a revision kept is read only where a deployment replaces it, by [`make`](crate::make) through [`Kept::revision`], the one way in which kept texts are read, with no check. Texts that it does not read are not what was kept, so they are [`Unmade::KeptAstray`]: what mends them is the store or the build, never another deployment.

use std::collections::BTreeMap;

use graphs::{Digest, WorkflowName};
use releases::Differs;

use crate::deploy::astray;
use crate::differs::differs;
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

    /// Retires `workflow`: it has no live revision after.
    pub(crate) fn remove(&mut self, workflow: &WorkflowName) {
        self.revisions.remove(workflow.as_str());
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

    /// Returns what differs between it and `after`, which takes its place (deployments §6), its texts read by [`Kept::revision`] where it was kept.
    ///
    /// A kept revision's kinds are those that it was kept with, each a field of the digest that it was kept under (deployments §3): one among them that this build's reading of its document does not name is named as differing where `after` holds none of it, so that every difference between the two digests is in a list (§6).
    ///
    /// # Errors
    ///
    /// [`Unmade::KeptAstray`] of a revision kept whose texts [`Kept::revision`] does not read.
    pub(crate) fn differs(&self, after: &Revision) -> Result<Differs, Unmade> {
        let after = (after.document().iter(), &after.kinds());
        match self {
            Self::Made(before) => Ok(differs((before.document().iter(), &before.kinds()), after)),
            Self::Kept(kept) => {
                let before = kept.revision().ok_or_else(|| astray(kept))?;
                Ok(differs((before.members(), before.kinds()), after))
            }
        }
    }
}
