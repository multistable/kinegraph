// SPDX-License-Identifier: Apache-2.0
//! What a deployment makes: the revisions that it states made live, and its changes (deployments §5, §6).

use std::collections::BTreeMap;

use releases::Change;

use crate::differs::differs;
use crate::live::Compared;
use crate::{Live, Revision, Unmade};

/// What a deployment makes (deployments §5): what is live after it, the revisions that it made live, and its changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// What is live after the deployment.
    live: Live,
    /// The revisions that the deployment made live, in the order of their workflows' names.
    revisions: Vec<Revision>,
    /// The changes, in the order of their workflows' names.
    changes: Vec<Change>,
}

impl Made {
    /// Returns what is live after the deployment.
    #[must_use]
    pub fn live(&self) -> &Live {
        &self.live
    }

    /// Returns the revisions that the deployment made live, one for each change, in the order of their workflows' names. One that its workflow had already is that one, since a revision is named by its digest (law D3).
    #[must_use]
    pub fn revisions(&self) -> &[Revision] {
        &self.revisions
    }

    /// Returns the changes, in the order of their workflows' names (deployments §7).
    #[must_use]
    pub fn changes(&self) -> &[Change] {
        &self.changes
    }
}

/// Returns what a deployment that states `stated` makes over `live` (deployments §5, §6).
///
/// Each revision stated becomes the live one of its workflow. A workflow that had no live revision is added; one whose live revision was another is changed, with what differs between the two; one whose live revision is the one stated is no change. A workflow that is not stated stays as it is, since this build does not prune. The changes, and the revisions made live, stand in the order of their workflows' names as text.
///
/// `stated` has passed its judgment, which refuses two workflows of one name (deployments §8, `name_twice`); of two revisions of one workflow, the later given stands.
///
/// # Errors
///
/// [`Unmade::KeptAstray`] where a live revision that a revision stated takes the place of was read back from what was kept, and its texts cannot be read for what differs or make another digest than the one that it was kept under (deployments §1); never [`Unmade::Refused`]. A live revision that no revision stated replaces is not read.
pub fn make(live: &Live, stated: impl IntoIterator<Item = Revision>) -> Result<Made, Unmade> {
    let mut after = live.clone();
    let mut revisions = Vec::new();
    let mut changes = Vec::new();
    let stated: BTreeMap<String, Revision> = (stated.into_iter())
        .map(|revision| (revision.workflow().as_str().to_owned(), revision))
        .collect();
    for revision in stated.values() {
        let workflow = revision.workflow().clone();
        let digest = revision.digest().clone();
        match live.held(&workflow) {
            None => changes.push(Change::Added {
                workflow,
                revision: digest,
            }),
            Some(before) if before.digest() == revision.digest() => continue,
            Some(before) => changes.push(Change::Changed {
                workflow,
                revision: digest,
                differs: differs(&before.compared()?, &Compared::of(revision)),
            }),
        }
        revisions.push(revision.clone());
        after.insert(revision);
    }
    Ok(Made {
        live: after,
        revisions,
        changes,
    })
}
