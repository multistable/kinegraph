// SPDX-License-Identifier: Apache-2.0
//! What the tests share beside `shared`, which gives the busy times and a folder of each test's own: a database of each test's own, with releases' tables made in it, by both of its moves.

use std::path::{Path, PathBuf};
use std::time::Duration;

use kinegraph_releases_sqlite::{KEEP_DEPLOYMENTS, MAKE_TABLES, Tables};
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
