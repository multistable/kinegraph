// SPDX-License-Identifier: Apache-2.0
//! What the tests share: a database of each test's own, releases' tables made in it, the busy times that they give, and a revision and a deployment to keep.

use std::fs;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::time::Duration;

use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::Deployment;
use kinegraph_releases_sqlite::{MAKE_TABLES, Tables};
use sqlite::{Connection, forward, make, memory, open};

/// The busy time of a connection that waits for whatever another holds in these tests.
pub(crate) const PATIENT: Duration = Duration::from_secs(10);

/// The busy time of a connection that is to find the database busy.
pub(crate) const HASTY: Duration = Duration::from_millis(50);

/// Returns the path of a database of the test `name`'s own, under cargo's own temporary folder, in a folder emptied, with releases' tables made in it.
pub(crate) fn database(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("releases-sqlite")
        .join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    let path = folder.join("store.db");
    let mut connection = make(&path, PATIENT).unwrap();
    forward(&mut connection, &[MAKE_TABLES]).unwrap();
    path
}

/// Returns a connection to the database at `path`, which waits `busy` for another's lock.
pub(crate) fn connection(path: &Path, busy: Duration) -> Connection {
    open(path, busy).unwrap()
}

/// Returns the adapter over a database in memory, with releases' tables made in it.
pub(crate) fn in_memory() -> Tables {
    let mut connection = memory().unwrap();
    forward(&mut connection, &[MAKE_TABLES]).unwrap();
    Tables::new(connection)
}

/// Returns a revision of `workflow`, under a digest of `byte`, with `document` and `manifests` as its texts: the adapter judges none of them.
pub(crate) fn revision(workflow: &str, byte: u8, document: &str, manifests: &[&str]) -> Kept {
    Kept {
        workflow: WorkflowName(workflow.to_owned()),
        digest: Digest::from_sha256([byte; 32]),
        document: document.to_owned(),
        manifests: manifests.iter().map(|&text| text.to_owned()).collect(),
    }
}

/// Returns a deployment over the deployment numbered `after`, or over none where it is 0, that made `live` live.
pub(crate) fn over(after: u32, live: &[&Kept]) -> Deployment {
    Deployment {
        after: NonZeroU32::new(after),
        live: live.iter().map(|&kept| kept.clone()).collect(),
    }
}
