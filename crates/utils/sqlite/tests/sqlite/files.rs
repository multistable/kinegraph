// SPDX-License-Identifier: Apache-2.0
//! What the tests of each crate that reaches SQLite share: a folder of each test's own, emptied as it starts, the busy times that they give, what a folder holds, and a file in the rollback journal, with or without the journal that a stopped writer leaves. It stands once, here, and the tests of other crates include it by its path, naming SQLite's crate `kinegraph_sqlite`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use kinegraph_sqlite::Connection;

/// The busy time of a connection that waits for whatever another holds in these tests.
pub(crate) const PATIENT: Duration = Duration::from_secs(10);

/// The busy time of a connection that is to find the database busy.
pub(crate) const HASTY: Duration = Duration::from_millis(50);

/// Returns a folder of the test `name`'s own, under cargo's own temporary folder, in a folder of the package that the test is of, empty.
pub(crate) fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(env!("CARGO_PKG_NAME"))
        .join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Returns what `folder` holds: the name and the bytes of each file in it, in the order of their names.
pub(crate) fn listing(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut held: Vec<(String, Vec<u8>)> = (fs::read_dir(folder).unwrap())
        .map(|entry| {
            let entry = entry.unwrap();
            let bytes = fs::read(entry.path()).unwrap_or_default();
            (entry.file_name().to_string_lossy().into_owned(), bytes)
        })
        .collect();
    held.sort();
    held
}

/// Makes the file at `path`, with its folders, as SQLite makes a database where nothing asks it for the write-ahead log: in the rollback journal, at `version`.
pub(crate) fn journaled(path: &Path, version: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let connection = Connection::open(path).unwrap();
    connection
        .pragma_update(None, "user_version", version)
        .unwrap();
}

/// Makes the file at `path`, in the rollback journal at `version`, with the journal beside it that a writer leaves which stopped inside a transaction: the file holds pages that the transaction wrote, among them one that writes the version 7, and the journal holds what they were. The writer's file and journal are copied to `path` while its transaction is open, so that no connection holds a lock on `path`, as none does once a writer is stopped.
pub(crate) fn hot(path: &Path, version: u32) {
    let writer = path.with_extension("writer");
    journaled(&writer, version);
    let connection = Connection::open(&writer).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE written (x BLOB);
             PRAGMA cache_size = 1;
             BEGIN IMMEDIATE;
             PRAGMA user_version = 7;
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 400)
             INSERT INTO written SELECT randomblob(1000) FROM n;",
        )
        .unwrap();
    let journal = |file: &Path| PathBuf::from(format!("{}-journal", file.display()));
    assert!(journal(&writer).exists());
    fs::copy(&writer, path).unwrap();
    fs::copy(journal(&writer), journal(path)).unwrap();
    drop(connection);
    fs::remove_file(&writer).unwrap();
}
