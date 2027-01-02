// SPDX-License-Identifier: Apache-2.0
//! What the adapter of `keeping.rs`, beside this file, answers of one space where it keeps with a fault that reads it by what other spaces keep.

use kinegraph_access::Space;
use kinegraph_deployments::Kept;
use kinegraph_graphs::WorkflowName;
use kinegraph_releases::{Change, Workflow};

use super::{Fault, Keeping};

impl Keeping {
    /// Returns `own`, a deployment read back from its space, or, where it keeps with that fault, with whether it pruned, the labels or the evidence of the first of `every`, the deployments of its number of every space that kept one, in the order of their names; or with what differs in each change of `own`'s workflows in any of them.
    pub(super) fn hung(
        &self,
        mut own: kinegraph_releases::Deployment,
        every: &[kinegraph_releases::Deployment],
    ) -> kinegraph_releases::Deployment {
        if self.has(Fault::PruneOfAnySpace) {
            own.prune = every[0].prune;
        }
        if self.has(Fault::LabelsOfAnySpace) {
            own.labels.clone_from(&every[0].labels);
        }
        if self.has(Fault::EvidenceOfAnySpace) {
            own.evidence.clone_from(&every[0].evidence);
        }
        if self.has(Fault::DiffersOfAnySpace) {
            for change in &mut own.changes {
                *change = differing_elsewhere(change, every);
            }
        }
        own
    }

    /// Returns whether it keeps with [`Fault::RetiredOfAnySpace`] and any space retired the workflow `name`.
    pub(super) fn retired_anywhere(&self, name: &str) -> bool {
        self.has(Fault::RetiredOfAnySpace)
            && (self.spaces.lock().unwrap().values())
                .flat_map(|kept| &kept.deployments)
                .flat_map(|deployment| &deployment.changes)
                .any(|change| {
                    matches!(change, Change::Retired { workflow } if workflow.as_str() == name)
                })
    }

    /// Returns `own`, a workflow as its space lists it, or, where it keeps with that fault, with no live revision where any space retired it, or with the one of the last space, in the order of their names, in which it is live too.
    pub(super) fn listed(&self, own: Workflow) -> Workflow {
        let name = own.name.as_str();
        let revision = if self.retired_anywhere(name) {
            None
        } else if self.has(Fault::ListedOfAnySpace) && own.revision.is_some() {
            (self.spaces.lock().unwrap().values().rev())
                .flat_map(|kept| &kept.live)
                .find(|(live, _)| live == name)
                .map(|(_, digest)| digest.clone())
        } else {
            own.revision.clone()
        };
        Workflow { revision, ..own }
    }

    /// Returns the names that a list asked past `after` has beside those of its space: none, or, where it keeps with [`Fault::PagedOfAnySpace`] and `after` is given, that of each workflow of every space.
    pub(super) fn strays(&self, after: Option<&WorkflowName>) -> Vec<String> {
        if !self.has(Fault::PagedOfAnySpace) || after.is_none() {
            return Vec::new();
        }
        (self.spaces.lock().unwrap().values())
            .flat_map(|kept| &kept.revisions)
            .map(|revision| revision.workflow.as_str().to_owned())
            .collect()
    }

    /// Returns `own`, a revision as its space keeps it, or, where it keeps with [`Fault::TextsOfAnySpace`], as the first space, in the order of their names, that keeps it does.
    pub(super) fn read_back(&self, own: Kept) -> Kept {
        if !self.has(Fault::TextsOfAnySpace) {
            return own;
        }
        let first = (self.spaces.lock().unwrap().values())
            .flat_map(|kept| self.found(kept, own.workflow.as_str(), &own.digest))
            .next();
        first.unwrap_or(own)
    }

    /// Returns whether `space` finds `revision`, which it keeps: always, or, where it keeps with [`Fault::FoundInOneSpace`], where no space after it, in the order of their names, keeps it too.
    pub(super) fn finds(&self, space: &Space, revision: &Kept) -> bool {
        let (workflow, digest) = (revision.workflow.as_str(), &revision.digest);
        !self.has(Fault::FoundInOneSpace)
            || (self.spaces.lock().unwrap().iter())
                .rfind(|(_, kept)| !self.found(kept, workflow, digest).is_empty())
                .is_some_and(|(last, _)| last == space.as_str())
    }
}

/// Returns `change`, or, where it added a workflow whose live revision a deployment of `every` changed, a change of `changed` with what differs in that one.
fn differing_elsewhere(change: &Change, every: &[kinegraph_releases::Deployment]) -> Change {
    let Change::Added { workflow, revision } = change else {
        return change.clone();
    };
    let differs = (every.iter().flat_map(|deployment| &deployment.changes)).find_map(|other| {
        if let Change::Changed {
            workflow: changed,
            revision: _,
            differs,
        } = other
            && changed == workflow
        {
            return Some(differs);
        }
        None
    });
    differs.map_or_else(
        || change.clone(),
        |differs| Change::Changed {
            workflow: workflow.clone(),
            revision: revision.clone(),
            differs: differs.clone(),
        },
    )
}
