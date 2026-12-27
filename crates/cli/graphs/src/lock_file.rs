// SPDX-License-Identifier: Apache-2.0
//! A folder's lock file, `kinds.lock.json`, read as text (manifest §5): the one reading of it that the leaves share.

use std::path::Path;

use cli_runtime::{NotText, file_text};

/// The name of the lock file in a folder (manifest §5).
pub const LOCK_FILE: &str = "kinds.lock.json";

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
