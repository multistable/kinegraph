// SPDX-License-Identifier: Apache-2.0
//! A folder's lock file, `kinds.lock.json`, read as text (manifest §5): the one reading of it that the leaves share, and the lock file of a document's own folder, read once for each folder, by which `check` and `test` read it beside the documents that they take.

use std::path::{Path, PathBuf};

use cli_runtime::{NotText, file_text, same_file};

use crate::names::LOCK_FILE;

/// Returns the text of the lock file in `folder`, or none where the folder holds none.
///
/// # Errors
///
/// `read_refused` or `file_unreadable` of a lock file that stands there and is not read as text.
pub fn lock_text(folder: &Path) -> Result<Option<String>, NotText> {
    match file_text(&folder.join(LOCK_FILE)) {
        Ok(text) => Ok(Some(text)),
        Err(NotText::NoFile(_)) => Ok(None),
        Err(not_text @ (NotText::ReadRefused(_) | NotText::Unreadable(_))) => Err(not_text),
    }
}

/// The lock file of a document's own folder, read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lock {
    /// The folder, as the system resolves it through each link and `..`, by which its lock file is read once however its documents' paths reach it.
    pub folder: PathBuf,
    /// The lock file's path, under that folder.
    pub path: PathBuf,
    /// Its text, or none where the folder holds no lock file.
    pub text: Option<String>,
}

/// Returns the place, among `locks`, of the lock file of `document`'s own folder, the folder of its path as the system resolves it, read at its path under that folder where none of `locks` is of that folder.
///
/// # Errors
///
/// `read_refused` or `file_unreadable` of a lock file that stands there and is not read as text.
pub fn lock_beside(document: &Path, locks: &mut Vec<Lock>) -> Result<usize, NotText> {
    let document = same_file(document);
    let folder = same_file(document.parent().unwrap_or(&document));
    if let Some(place) = locks.iter().position(|lock| lock.folder == folder) {
        return Ok(place);
    }
    let path = folder.join(LOCK_FILE);
    let text = lock_text(&folder)?;
    locks.push(Lock { folder, path, text });
    Ok(locks.len().saturating_sub(1))
}
