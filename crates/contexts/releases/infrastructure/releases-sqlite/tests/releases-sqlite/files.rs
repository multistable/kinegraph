// SPDX-License-Identifier: Apache-2.0
//! What the tests share beside `shared`, which gives the busy times and a folder of each test's own: a database of each test's own, with releases' tables made in it, by both of its moves, and a revision and a deployment to keep.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Duration;

use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::Deployment;
use kinegraph_releases_sqlite::{KEEP_DEPLOYMENTS, MAKE_TABLES, Tables};
use releases::{Change, Labels};
use sqlite::{Connection, forward, make, memory, open};

use crate::shared::{PATIENT, folder};

/// Returns the path of a database of the test `name`'s own, in a folder of its own, emptied, with releases' tables made in it, by both of its moves.
pub(crate) fn database(name: &str) -> PathBuf {
    let path = folder(name).join("store.db");
    let mut connection = make(&path, PATIENT).unwrap();
    forward(&mut connection, &[MAKE_TABLES, KEEP_DEPLOYMENTS]).unwrap();
    path
}

/// Returns a connection to the database at `path`, which waits `busy` for another's lock.
pub(crate) fn connection(path: &Path, busy: Duration) -> Connection {
    open(path, busy).unwrap()
}

/// Returns the adapter over a database in memory, with releases' tables made in it, by both of its moves.
pub(crate) fn in_memory() -> Tables {
    let mut connection = memory().unwrap();
    forward(&mut connection, &[MAKE_TABLES, KEEP_DEPLOYMENTS]).unwrap();
    Tables::new(connection)
}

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
