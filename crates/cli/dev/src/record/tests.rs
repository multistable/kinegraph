// SPDX-License-Identifier: Apache-2.0
//! The tests of `dev`'s record of how the files under a project's folder stand, where the system lets a look read the folder, or a folder under it, in part or not at all. They read the record and why a look gives none, which the crate gives to no caller. They also give each case of `served` its folder.
//!
//! A folder is taken from a look by its permissions. Where a test runs as root, the system holds it to none, and each test says what it holds then.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use super::{Kept, NoLook, record};

/// Returns a folder of the test `name`'s own, empty, under the workspace's `target/tmp`, as the system resolves it; what a run that was killed left there is given back its permissions first, so that it can be removed. The cases of `served` take theirs from here too.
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
fn opened(folder: &Path) {
    given(folder, 0o755);
    for entry in fs::read_dir(folder).unwrap().flatten() {
        if entry.file_type().unwrap().is_dir() {
            opened(&entry.path());
        }
    }
}

/// Gives `folder` the permissions `mode`.
fn given(folder: &Path, mode: u32) {
    fs::set_permissions(folder, fs::Permissions::from_mode(mode)).unwrap();
}

/// A look at a project's folder that the system does not let it list, or reach, is no look: it says that the folder was not read, by the kind of the system's error, and never that it holds no file.
///
/// Scenario: a project's folder holds `kinegraph.toml`; it is made a folder that its owner may write and enter but not list, and looked at; it is made listable again, and the folder above it is made one that its owner may not enter, and the project's folder is looked at once more.
///
/// Expected behavior:
/// - where the system holds the test to the permissions: each look is not read, for `permission_denied`;
/// - where it does not, as it holds root to none: each look reads the folder, and its record holds `kinegraph.toml`.
#[test]
fn a_folder_that_cannot_be_read_is_not_read() {
    let session = folder("record-unread");
    let project = session.join("refunds");
    fs::create_dir(&project).unwrap();
    fs::write(project.join("kinegraph.toml"), "project = 1\n").unwrap();

    given(&project, 0o300);
    let unlisted = (
        fs::read_dir(&project).is_err(),
        record(&project, &Kept::default()),
    );
    given(&project, 0o755);
    given(&session, 0o600);
    let unreached = (
        fs::metadata(&project).is_err(),
        record(&project, &Kept::default()),
    );
    given(&session, 0o755);

    for (held, looked) in [unlisted, unreached] {
        if held {
            assert_eq!(looked, Err(NoLook::NotRead("permission_denied")));
        } else {
            let paths = looked.unwrap().files.into_keys().collect::<Vec<_>>();
            assert_eq!(paths, [PathBuf::from("kinegraph.toml")]);
        }
    }
}

/// A folder under the project's that cannot be read is left out of the record, with all that is under it, and the rest of the folder is recorded.
///
/// Scenario: a project's folder holds `kinegraph.toml` and `notes/today.txt`; `notes` is made a folder that its owner may write and enter but not list, and the project's folder is looked at.
///
/// Expected behavior:
/// - where the system holds the test to the permissions: the record holds `kinegraph.toml` alone;
/// - where it does not, as it holds root to none: it holds `kinegraph.toml` and `notes/today.txt`.
#[test]
fn a_folder_under_the_project_s_that_cannot_be_read_is_left_out() {
    let project = folder("record-unread-under");
    let notes = project.join("notes");
    fs::create_dir(&notes).unwrap();
    fs::write(project.join("kinegraph.toml"), "project = 1\n").unwrap();
    fs::write(notes.join("today.txt"), "today").unwrap();

    given(&notes, 0o300);
    let held = fs::read_dir(&notes).is_err();
    let looked = record(&project, &Kept::default());
    given(&notes, 0o755);

    let paths: Vec<String> = (looked.unwrap().files.keys())
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    if held {
        assert_eq!(paths, ["kinegraph.toml"]);
    } else {
        assert_eq!(paths, ["kinegraph.toml", "notes/today.txt"]);
    }
}
