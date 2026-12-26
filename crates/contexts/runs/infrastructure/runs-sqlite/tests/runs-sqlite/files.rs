// SPDX-License-Identifier: Apache-2.0
//! What the tests share beside `shared`, which gives the busy times and a folder of each test's own, and `made`, which gives what they keep: a database of each test's own, moved by runs' two moves, and the instants at which the tests of live runs make their calls.

use std::path::{Path, PathBuf};
use std::time::Duration;

use kinegraph_runs_sqlite::{MAKE_RUNNER_TABLE, MAKE_TABLES, Tables};
use runs::Instant;
use sqlite::{Connection, forward, make, memory, open};

use crate::shared::{PATIENT, folder};

/// runs' two moves, in their order: the one that makes its tables, and the one that makes the table of the store's runner.
pub(crate) const MOVES: [&str; 2] = [MAKE_TABLES, MAKE_RUNNER_TABLE];

/// Returns the path of a database of the test `name`'s own, in a folder of its own, emptied, moved by runs' two moves.
pub(crate) fn database(name: &str) -> PathBuf {
    let path = folder(name).join("store.db");
    let mut connection = make(&path, PATIENT).unwrap();
    forward(&mut connection, &MOVES).unwrap();
    path
}

/// Returns a connection to the database at `path`, which waits `busy` for another's lock.
pub(crate) fn connection(path: &Path, busy: Duration) -> Connection {
    open(path, busy).unwrap()
}

/// Returns the adapter over a database in memory, moved by runs' two moves.
pub(crate) fn in_memory() -> Tables {
    let mut connection = memory().unwrap();
    forward(&mut connection, &MOVES).unwrap();
    Tables::new(connection)
}

/// Returns the instant `seconds` past noon on 24 December 2026, at which the tests of live runs make their calls.
pub(crate) fn at(seconds: u64) -> Instant {
    let noon: Instant = "2026-12-24T12:00:00Z".parse().unwrap();
    noon.later_by(Duration::from_secs(seconds))
}
