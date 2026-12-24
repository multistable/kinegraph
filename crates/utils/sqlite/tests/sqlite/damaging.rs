// SPDX-License-Identifier: Apache-2.0
//! What the tests of SQLite's crate and of the adapters over it share of a damaged database: its pages past its first overwritten. It stands once, here, and the adapters' tests include it by its path.

use std::fs;
use std::path::Path;

/// Overwrites every byte of the database file at `path` past its first page of 4096 bytes with `0xff`, once every connection to it is closed, so that no write-ahead log is left.
pub(crate) fn damaged_past_its_first_page(path: &Path) {
    assert!(!path.with_extension("db-wal").exists());
    let mut file = fs::read(path).unwrap();
    assert!(file.len() > 4096, "{} bytes", file.len());
    for byte in file.iter_mut().skip(4096) {
        *byte = 0xff;
    }
    fs::write(path, file).unwrap();
}
