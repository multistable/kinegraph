// SPDX-License-Identifier: Apache-2.0
//! What a deployment makes: the revisions that it states made live, and its changes, among them the workflows that it retires where it prunes (deployments §5, §6).

use std::collections::{BTreeMap, BTreeSet};

use graphs::WorkflowName;
use releases::Change;

use crate::{Live, Revision, Unmade};

/// Whether a deployment prunes: what becomes of each workflow that is live in the space and that it does not state (deployments §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prune {
    /// It prunes: each live workflow that it does not state is retired.
    Retire,
    /// It does not prune: each live workflow that it does not state stays as it is.
    Leave,
}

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

    /// Returns the revisions that the deployment made live, one for each change of `added` or `changed`, in the order of their workflows' names. One that its workflow had already is that one, since a revision is named by its digest (law D3).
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

/// Returns what a deployment that states `stated`, and prunes as `prune` says, makes over `live` (deployments §5, §6).
///
/// Each revision stated becomes the live one of its workflow. A workflow that had no live revision is added; one whose live revision was another is changed, with what differs between the two; one whose live revision is the one stated is no change. A live workflow that is not stated is retired where the deployment prunes, and stays as it is where it does not. The changes and the revisions made live stand in the order of their workflows' names as text.
///
/// `stated` has passed its judgment, which refuses two workflows of one name (deployments §8, `name_twice`); of two revisions of one workflow, the later given stands.
///
/// # Errors
///
/// [`Unmade::KeptAstray`] where a live revision that a revision stated takes the place of was read back from what was kept, and [`Kept::revision`](crate::Kept::revision) does not read its texts (deployments §1); never [`Unmade::Refused`]. A live revision that no revision stated replaces is not read, whether it stays or is retired.
pub fn make(
    live: &Live,
    stated: impl IntoIterator<Item = Revision>,
    prune: Prune,
) -> Result<Made, Unmade> {
    let stated: BTreeMap<String, Revision> = (stated.into_iter())
        .map(|revision| (revision.workflow().as_str().to_owned(), revision))
        .collect();
    let unstated: BTreeMap<String, WorkflowName> = match prune {
        Prune::Retire => (live.revisions())
            .filter(|(workflow, _)| !stated.contains_key(workflow.as_str()))
            .map(|(workflow, _)| (workflow.as_str().to_owned(), workflow.clone()))
            .collect(),
        Prune::Leave => BTreeMap::new(),
    };
    let mut after = live.clone();
    let mut revisions = Vec::new();
    let mut changes = Vec::new();
    let names: BTreeSet<&String> = stated.keys().chain(unstated.keys()).collect();
    for name in names {
        if let Some(workflow) = unstated.get(name) {
            after.remove(workflow);
            changes.push(Change::Retired {
                workflow: workflow.clone(),
            });
            continue;
        }
        let Some(revision) = stated.get(name) else {
            continue;
        };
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
                differs: before.differs(revision)?,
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
