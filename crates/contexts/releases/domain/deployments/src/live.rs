// SPDX-License-Identifier: Apache-2.0
//! What is live in a space: at most one revision of each workflow (deployments §1, law D2).

use std::collections::BTreeMap;

use graphs::WorkflowName;

use crate::Revision;

/// What is live in a space: the live revision of each workflow that has one, by the workflow's name. A workflow that has none is not in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// Each live revision, by its workflow's name.
    revisions: BTreeMap<String, Revision>,
}

impl Live {
    /// Returns what is live where `revisions` are: of two revisions of one workflow, the later given stands, so a workflow has one at most.
    pub fn new(revisions: impl IntoIterator<Item = Revision>) -> Self {
        let mut live = Self::default();
        for revision in revisions {
            live.insert(revision);
        }
        live
    }

    /// Returns the live revision of `workflow`, or none where it has none.
    #[must_use]
    pub fn revision(&self, workflow: &WorkflowName) -> Option<&Revision> {
        self.revisions.get(workflow.as_str())
    }

    /// Returns the live revisions, in the order of their workflows' names as text.
    pub fn revisions(&self) -> impl Iterator<Item = &Revision> {
        self.revisions.values()
    }

    /// Makes `revision` the live revision of its workflow.
    pub(crate) fn insert(&mut self, revision: Revision) {
        self.revisions
            .insert(revision.workflow().as_str().to_owned(), revision);
    }
}
