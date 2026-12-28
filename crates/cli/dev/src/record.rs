// SPDX-License-Identifier: Apache-2.0
//! How the files under a project's folder stand, by which `dev` judges whether a change came (project §5).
//!
//! The record holds files and links, never folders: each by its path under the folder, with the device and the inode that it stands on, the instant at which it was last written, to the nanosecond, and its length, each as the entry's own, so that a link is recorded as itself and none of what it names. A file that was written since, moved in or out, or deleted stands otherwise, though it holds again what it held; a folder made or removed with nothing in it that counts is no change. A write in the same tick of the file system's clock as the look, of the same length and on the same inode, is not seen until the file is next written.
//!
//! What `dev` answers no change to is left out: a file or a folder whose name opens with a dot; the folder's own lock file, scenarios and event file; the files of its store, where they stand under the folder; and what the folder's own `.gitignore` ignores, as git reads one, which is read again at each look, and matched from the folder down, so that nothing under a folder that it ignores counts.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use cli_project::{DOCUMENT_ENDING, EVENT_FILE, LOCK_FILE, SCENARIO_ENDING};
use ignore::gitignore::{Gitignore, GitignoreBuilder};

/// The endings that SQLite gives the files that it keeps beside a store's.
const BESIDE_A_STORE: [&str; 3] = ["-wal", "-shm", "-journal"];

/// How a file or a link stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stamp {
    /// The device that it stands on.
    device: u64,
    /// Its inode there.
    inode: u64,
    /// When it was last written: whole seconds, and the nanoseconds past them.
    written: (i64, i64),
    /// Its length, in bytes.
    length: u64,
}

/// How the files under a project's folder stand.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Record {
    /// Each file and link that counts, by its path under the folder.
    files: BTreeMap<PathBuf, Stamp>,
}

/// Why a look at the project's folder gives no record, by which no change is judged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoLook {
    /// The folder is no longer there.
    Gone,
    /// The folder is there, and was not read, for the kind of the system's error that this holds, as [`cli_log::kind_of`] says it.
    NotRead(&'static str),
}

/// What a look at the folder leaves out beside what every look does: the files of `dev`'s own store, by their paths as the system resolves them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    /// The store's file and those beside it.
    files: Vec<PathBuf>,
}

impl Kept {
    /// Returns what is left out of the store whose file is `data`, where it keeps one: that file and those that SQLite keeps beside it, each by the path of its folder as the system resolves it, where that folder is there.
    pub(crate) fn of(data: Option<&Path>) -> Self {
        let Some(data) = data else {
            return Self::default();
        };
        let (Some(parent), Some(name)) = (data.parent(), data.file_name()) else {
            return Self::default();
        };
        let parent = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_owned());
        let name = name.to_string_lossy();
        let beside = BESIDE_A_STORE.map(|ending| parent.join(format!("{name}{ending}")));
        Self {
            files: std::iter::once(parent.join(&*name)).chain(beside).collect(),
        }
    }
}

impl Record {
    /// Returns the paths under the folder that stand otherwise in `now` than here: written, moved in or out, or deleted.
    pub(crate) fn changed(&self, now: &Self) -> BTreeSet<PathBuf> {
        let before =
            (self.files.iter()).filter(|(path, stamp)| now.files.get(*path) != Some(stamp));
        let after = (now.files.keys()).filter(|path| !self.files.contains_key(*path));
        before.map(|(path, _)| path).chain(after).cloned().collect()
    }
}

/// Returns whether `path`, under the project's folder, is a document: a file that stands in the folder itself, whose name ends as a document's does (command line §8).
pub(crate) fn is_document(path: &Path) -> bool {
    let mut parts = path.components();
    let first = parts.next();
    parts.next().is_none()
        && first.is_some_and(|part| {
            part.as_os_str()
                .to_str()
                .is_some_and(|name| name.ends_with(DOCUMENT_ENDING))
        })
}

/// Returns how the files under `folder`, a project's folder as the system resolves it, stand, but what `kept` and every look leave out.
///
/// A folder under it that cannot be read is left out, with all that is under it, as is an entry whose own stamp cannot be read. One that stands so at two looks reads as no change between them; one that comes to stand so reads as its files deleted, and they come back once it is read again. Either way the documents are not touched, since a document stands in the project's folder itself ([`is_document`]): a pass that such a look begins deploys the documents that the folder holds.
///
/// # Errors
///
/// [`NoLook::Gone`] where the folder is no longer there; [`NoLook::NotRead`] where the folder itself, or the list of what it holds, cannot be read for any other cause, since every file would otherwise read as deleted.
pub(crate) fn record(folder: &Path, kept: &Kept) -> Result<Record, NoLook> {
    let not_read = |error: &io::Error| {
        if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) {
            NoLook::Gone
        } else {
            NoLook::NotRead(cli_log::kind_of(error))
        }
    };
    match fs::metadata(folder) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => return Err(NoLook::Gone),
        Err(error) => return Err(not_read(&error)),
    }
    let mut listing = Some(fs::read_dir(folder).map_err(|error| not_read(&error))?);
    let ignored = ignored(folder);
    let mut files = BTreeMap::new();
    let mut folders = Vec::new();
    while let Some(entries) = listing.take() {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(under) = path.strip_prefix(folder) else {
                continue;
            };
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let is_folder = metadata.is_dir();
            if left_out(under, &path, kept) || ignored.matched(&path, is_folder).is_ignore() {
                continue;
            }
            if is_folder {
                folders.push(path);
            } else {
                files.insert(under.to_owned(), stamp(&metadata));
            }
        }
        listing = std::iter::from_fn(|| folders.pop()).find_map(|within| fs::read_dir(within).ok());
    }
    Ok(Record { files })
}

/// Returns what the `.gitignore` of `folder` ignores, as git reads one, or nothing where the folder holds none or it is not read.
fn ignored(folder: &Path) -> Gitignore {
    let mut builder = GitignoreBuilder::new(folder);
    let file = folder.join(".gitignore");
    if fs::symlink_metadata(&file).is_ok() {
        // A file that is not read, as one that is not there, ignores nothing.
        let _unread = builder.add(&file);
    }
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

/// Returns whether the entry at `path`, which is `under` the folder, is left out by every look, or by `kept`.
fn left_out(under: &Path, path: &Path, kept: &Kept) -> bool {
    let name = under.file_name().map(|name| name.to_string_lossy());
    let Some(name) = name else {
        return true;
    };
    if name.starts_with('.') || kept.files.iter().any(|file| file == path) {
        return true;
    }
    let in_the_folder = under.components().nth(1).is_none();
    in_the_folder && (name == LOCK_FILE || name == EVENT_FILE || name.ends_with(SCENARIO_ENDING))
}

/// Returns how the entry of `metadata` stands, as the entry's own.
fn stamp(metadata: &fs::Metadata) -> Stamp {
    Stamp {
        device: metadata.dev(),
        inode: metadata.ino(),
        written: (metadata.mtime(), metadata.mtime_nsec()),
        length: metadata.size(),
    }
}

#[cfg(test)]
pub(crate) mod tests;
