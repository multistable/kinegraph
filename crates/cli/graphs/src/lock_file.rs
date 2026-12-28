// SPDX-License-Identifier: Apache-2.0
//! A folder's lock file, `kinds.lock.json`, read as text (manifest §5): the one reading of it that the leaves share.

use std::path::Path;

use cli_project::LOCK_FILE;
use cli_runtime::{NotText, file_text};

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
