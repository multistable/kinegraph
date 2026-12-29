// SPDX-License-Identifier: Apache-2.0
//! What a path that a program is told names, as a start asks before it takes the path (settings §1, §4.8): a file that the program can read, one that is not there, or why it is neither. Whoever names a file writes its own refusal from it, and says what a file that is not there is to it.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// What a path names, read from the folder that the program was started in where it is relative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Probed {
    /// A regular file that the program can open, by its path.
    Readable(PathBuf),
    /// Nothing, by the path at which a file would be.
    Missing(PathBuf),
    /// The path is relative, and the folder that the program was started in is gone.
    NoFolder,
    /// Something that the program cannot read as a file, and why, in words that a refusal ends with. The words never repeat the path.
    Unreadable(String),
}

/// Returns what `path` names, read from the folder that `folder` gives where it is relative, and only then. What the path is is asked before anything is opened, so that nothing is opened that is not a regular file, and a path whose text names a folder is unreadable whether or not anything is there.
#[must_use]
pub fn probed(path: &Path, folder: &dyn Fn() -> Option<PathBuf>) -> Probed {
    if !names_a_file(path) {
        return Probed::Unreadable("it names a folder, not a file".to_owned());
    }
    let Some(file) = resolved(path, folder) else {
        return Probed::NoFolder;
    };
    let why = match std::fs::metadata(&file) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Probed::Missing(file),
        Err(error) => format!("it is not read: {error}"),
        Ok(metadata) if metadata.is_dir() => "it is a folder".to_owned(),
        Ok(metadata) if !metadata.is_file() => "it is not a file".to_owned(),
        Ok(_) => match std::fs::File::open(&file) {
            Ok(_) => return Probed::Readable(file),
            Err(error) => format!("it is not read: {error}"),
        },
    };
    Probed::Unreadable(why)
}

/// Returns the file that `named` names: itself where it is absolute, and otherwise read from the folder that `folder` gives, which is asked for only then; none where that folder cannot be read.
#[must_use]
pub fn resolved(named: &Path, folder: &dyn Fn() -> Option<PathBuf>) -> Option<PathBuf> {
    if named.is_absolute() {
        return Some(named.to_owned());
    }
    folder().map(|folder| folder.join(named))
}

/// Returns whether `path`'s text names a file: whether its last part, after its last separator, is a name, and not empty, `.` or `..`, each of which names a folder.
fn names_a_file(path: &Path) -> bool {
    let text = path.as_os_str().as_encoded_bytes();
    let last = (text.rsplit(|byte| std::path::is_separator(char::from(*byte)))).next();
    !matches!(last, None | Some(b"" | b"." | b".."))
}
