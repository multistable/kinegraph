// SPDX-License-Identifier: Apache-2.0
//! What the tests of this crate share with those of each crate that includes it: a folder of each test's own, emptied as it starts, and the busy times that a test may give a connection to SQLite. It stands once, here, and the tests of other crates include it by its path.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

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
