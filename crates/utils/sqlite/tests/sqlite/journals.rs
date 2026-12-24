// SPDX-License-Identifier: Apache-2.0
//! What the tests of SQLite's crate and of the store's share that names SQLite's crate: the files of a database in the rollback journal, one at a version and one with the journal that a writer leaves which stopped inside a transaction; what a folder holds; and the names of a database's tables. It stands once, here, and the store's tests include it by its path, naming SQLite's crate `kinegraph_sqlite`.

use std::fs;
use std::path::{Path, PathBuf};

use kinegraph_sqlite::Connection;

/// Returns the names of the tables of the database that `connection` reaches, in the order of their names.
pub(crate) fn tables(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name")
        .unwrap();
    statement
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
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

/// Makes the file at `path`, in the rollback journal at `version`, with the journal beside it that a writer leaves which stopped inside a transaction, and returns the bytes that the file held before that transaction began. The transaction writes more pages than its cache holds, so that they spill into the file, past the count of pages in its header, and the journal holds what the file held before; the file's first page, which holds the count and the version, stays in the cache, so that the file reads as it did before whether or not its journal is rolled back, and its bytes alone tell the two apart. That spill rests on the page size and the cache spill of the bundled build of SQLite, its defaults: without it the journal that the writer leaves is not one that SQLite rolls back, and it stays beside the file after a reading, where the tests that read the file hold that it is gone. The writer's file and journal are copied to `path` while its transaction is open, so that no connection holds a lock on `path`, as none does once a writer is stopped.
pub(crate) fn hot(path: &Path, version: u32) -> Vec<u8> {
    let writer = path.with_extension("writer");
    journaled(&writer, version);
    let connection = Connection::open(&writer).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE written (x BLOB);
             PRAGMA cache_size = 1;",
        )
        .unwrap();
    let before = fs::read(&writer).unwrap();
    connection
        .execute_batch(
            "BEGIN IMMEDIATE;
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
    before
}
