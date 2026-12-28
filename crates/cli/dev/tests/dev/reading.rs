// SPDX-License-Identifier: Apache-2.0
//! What `dev` reads of its folder before it makes anything, asked through the crate's exports, of a folder that the system refuses to list.
//!
//! A folder is taken from the reader by its permissions. Where a test runs as root, the system holds it to none, and the test says what it holds then. Each folder is under the workspace's `target/tmp`, and is given back its permissions before it is removed.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use kinegraph_cli_dev::{Read, read};
use output::{FileRefused, ProgramRefusal};

/// Returns a folder of the test `name`'s own, empty, under the workspace's `target/tmp`, as the system resolves it; what a run that was killed left there is given back its permissions first, so that it can be removed.
fn folder(name: &str) -> PathBuf {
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
        for entry in fs::read_dir(&folder).into_iter().flatten().flatten() {
            given(&entry.path(), 0o755);
        }
        given(&folder, 0o755);
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    fs::canonicalize(&folder).unwrap()
}

/// Gives the folder at `path` the permissions `mode`.
fn given(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// A project's folder that the system refuses to list is refused as `check` refuses it, `read_refused`, with the folder's path as the system resolves it and what the system said, and never as a folder that holds no document.
///
/// Scenario: a project's folder holds `kinegraph.toml` and the document of a workflow; it is made a folder that its owner may write and enter but not list, and read as `dev` reads it before it makes anything; it is given back its permissions and read once more.
///
/// Expected behavior:
/// - where the system holds the test to the permissions: the first read is `read_refused`, with the folder's path and words of the system's;
/// - where it does not, as it holds root to none: the first read gives the folder;
/// - the second read gives the folder.
#[test]
fn a_folder_that_cannot_be_listed_is_refused_as_check_refuses_it() {
    let session = folder("reading-unlisted");
    let project = session.join("refunds");
    fs::create_dir(&project).unwrap();
    fs::write(
        project.join("kinegraph.toml"),
        "project = 1\n\n[[workers]]\ncommand = [\"/bin/sh\"]\n",
    )
    .unwrap();
    fs::write(project.join("refunds.workflow.json"), "{}\n").unwrap();

    given(&project, 0o300);
    let held = fs::read_dir(&project).is_err();
    let unlisted = read(project.clone());
    given(&project, 0o755);
    let listed = read(project.clone());

    let path = project.to_string_lossy().into_owned();
    if held {
        assert!(
            matches!(
                &unlisted,
                Err(ProgramRefusal::ReadRefused(FileRefused { path: refused, why }))
                    if *refused == path && !why.is_empty()
            ),
            "{unlisted:?}"
        );
    } else {
        assert_eq!(
            unlisted,
            Ok(Read {
                folder: project.clone()
            })
        );
    }
    assert_eq!(listed, Ok(Read { folder: project }));
}
