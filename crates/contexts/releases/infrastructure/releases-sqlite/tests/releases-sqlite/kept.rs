// SPDX-License-Identifier: Apache-2.0
//! What the tests of releases' adapters keep, whichever store they keep it in: a revision and a deployment. The tests of each adapter take this file by its path.

use std::num::NonZeroU32;

use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::Deployment;
use releases::{Change, Labels};

/// Returns a revision of `workflow`, under a digest of `byte`, with `document` and `manifests` as its texts: the adapter judges none of them.
pub(crate) fn revision(workflow: &str, byte: u8, document: &str, manifests: &[&str]) -> Kept {
    Kept {
        workflow: WorkflowName::written(workflow).unwrap(),
        digest: Digest::from_sha256([byte; 32]),
        document: document.to_owned(),
        manifests: manifests.iter().map(|&text| text.to_owned()).collect(),
    }
}

/// Returns a deployment over the deployment numbered `after`, or over none where it is 0, that made `live` live, each as its workflow added: made by `dev`, not pruning, with no label and no evidence.
pub(crate) fn over(after: u32, live: &[&Kept]) -> Deployment {
    Deployment {
        after: NonZeroU32::new(after),
        made_by: "dev".to_owned(),
        made_at: "2026-12-27T09:30:00Z".parse().unwrap(),
        prune: false,
        labels: Labels::default(),
        evidence: None,
        live: live.iter().map(|&kept| kept.clone()).collect(),
        changes: (live.iter())
            .map(|kept| Change::Added {
                workflow: kept.workflow.clone(),
                revision: kept.digest.clone(),
            })
            .collect(),
    }
}
