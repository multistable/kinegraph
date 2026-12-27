// SPDX-License-Identifier: Apache-2.0
//! The new project on the disk (project §3): its folder, made under the folder in which the program was started, as the system resolves that folder, and its files, written in their order. Nothing that stands at the new folder's path is written into or replaced: a file, a folder or a link there, one that leads nowhere too, refuses the leaf as `path_taken`. A write that the system refuses refuses it as `write_refused`, with the path and the system's words; once the folder is made, the leaf removes it, where the system lets it, so that the same invocation may be given again.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use cli_runtime::cut_path;
use output::{FileRefused, PathTaken, ProgramRefusal};

/// What writes a file's bytes at a path: the system's own write, or one that a test gives to refuse a write.
pub type Write<'w> = dyn FnMut(&Path, &[u8]) -> io::Result<()> + 'w;

/// Makes the folder `name` under `started`, the folder in which the program was started, and writes `files` in it, in their order, each by `write` at its path from the folder; and returns the folder, as the system resolves it.
///
/// # Errors
///
/// `path_taken` where anything stands at the folder's path, and `write_refused` where the system refuses to resolve `started`, to say what stands at the path, to make the folder, or to write a file, the first of them; after a write of the last two is refused, the folder is removed where the system lets it.
pub(crate) fn written(
    started: io::Result<PathBuf>,
    name: &str,
    files: &[(String, String)],
    write: &mut Write<'_>,
) -> Result<PathBuf, ProgramRefusal> {
    let refused = |path: &Path, error: &io::Error| {
        ProgramRefusal::WriteRefused(FileRefused {
            path: cut_path(path),
            why: error.to_string(),
        })
    };
    let started = started.map_err(|error| refused(Path::new(name), &error))?;
    let started =
        fs::canonicalize(&started).map_err(|error| refused(&started.join(name), &error))?;
    let folder = started.join(name);
    let taken = || {
        ProgramRefusal::PathTaken(PathTaken {
            path: cut_path(&folder),
        })
    };
    match fs::symlink_metadata(&folder) {
        Ok(_) => return Err(taken()),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(refused(&folder, &error)),
    }
    match fs::create_dir(&folder) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::AlreadyExists => return Err(taken()),
        Err(error) => return Err(refused(&folder, &error)),
    }
    for (path, text) in files {
        let path = folder.join(path);
        let made = match path.parent() {
            Some(parent) if parent != folder => fs::create_dir_all(parent),
            Some(_) | None => Ok(()),
        };
        if let Err(error) = made.and_then(|()| write(&path, text.as_bytes())) {
            let _ = fs::remove_dir_all(&folder);
            return Err(refused(&path, &error));
        }
    }
    Ok(folder)
}
