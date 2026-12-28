// SPDX-License-Identifier: Apache-2.0
//! A folder of a test's own, and the permissions that a test takes from a folder and gives back: for the tests of `dev` through what its crate exports, and for the crate's own, which take this file by its path.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

/// Returns a folder of the test `name`'s own, empty, under the workspace's `target/tmp`, as the system resolves it; what a run that was killed left there is given back its permissions first, so that it can be removed.
pub(crate) fn folder(name: &str) -> PathBuf {
    let folder = [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "..",
        "target",
        "tmp",
        &format!("kinegraph-cli-dev-{name}"),
    ]
    .iter()
    .collect::<PathBuf>();
    if folder.exists() {
        opened(&folder);
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    fs::canonicalize(&folder).unwrap()
}

/// Gives `folder`, and each folder under it, the permissions of a folder that its owner may list, enter and write, each before it is listed, as a case that took them away gives them back.
pub(crate) fn opened(folder: &Path) {
    given(folder, 0o755);
    for entry in fs::read_dir(folder).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            opened(&entry.path());
        }
    }
}

/// Gives `folder` the permissions `mode`.
pub(crate) fn given(folder: &Path, mode: u32) {
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
}
