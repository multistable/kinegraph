// SPDX-License-Identifier: Apache-2.0
//! The files that a leaf takes of the paths that it is given (command line §8): a path names a file or a folder. A file is taken whatever its name. Of a folder, the files that stand in it whose names end in the leaf's own ending, `.workflow.json` for documents and `.scenario.json` for scenarios, and none of a folder beneath it, each in the order of their names, byte by byte; a folder that stands in it is no file, whatever its name. Given no path, the leaf works on the folder in which the program was started. A file that two paths give is taken once, by its path as the system resolves it, where it first comes.
//!
//! Every path is read before anything is judged, in the order given, and the first that is refused refuses them all: `no_file` of a path where nothing stands, with the path as the system resolves it, and of a folder that holds none of the files that the leaf takes of it, with the folder's path; `read_refused` of a path or a folder that the system refuses to read, with what it said. A relative path, or none, where the folder that the program was started in cannot be read is `no_file` of the path as it was given, `.` for none. Each path is held as a line carries a text that the caller gave, by [`cut_path`].

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use output::{FileRefused, NoFile};

use super::cut_path;
use super::file::{NotText, resolved};

/// Returns the files that a leaf takes of `paths`, in their order, each once: a file as it is, and of a folder the files in it whose names end in `ending`, in the order of their names, byte by byte; of no path, the folder that `folder` gives, the one in which the program was started, which is asked for only where a path is relative or none is given.
///
/// # Errors
///
/// [`NotText`] of the first path, in the order given, that is refused: `no_file` where nothing stands there, or where a folder holds none of the files that the leaf takes of it; `read_refused` where the system refuses to read it.
pub fn taken(
    paths: &[PathBuf],
    ending: &str,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Vec<PathBuf>, NotText> {
    if paths.is_empty() {
        let started = folder().ok_or_else(|| {
            NotText::NoFile(NoFile {
                path: cut_path(Path::new(".")),
            })
        })?;
        return of_path(&started, ending);
    }
    let mut files: Vec<PathBuf> = Vec::new();
    for named in paths {
        let Some(path) = resolved(named, folder) else {
            return Err(NotText::NoFile(NoFile {
                path: cut_path(named),
            }));
        };
        for file in of_path(&path, ending)? {
            if !files.contains(&file) {
                files.push(file);
            }
        }
    }
    Ok(files)
}

/// Returns what a leaf takes of `path`, as the system resolves it: itself where it is no folder, and otherwise the files in it whose names end in `ending`, in the order of their names, byte by byte.
///
/// # Errors
///
/// [`NotText`] of `no_file` where nothing stands at `path`, or the folder holds no such file, and of `read_refused` where the system refuses to read it.
fn of_path(path: &Path, ending: &str) -> Result<Vec<PathBuf>, NotText> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => in_folder(path, ending),
        Ok(_) => Ok(vec![path.to_owned()]),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Err(NotText::NoFile(NoFile {
                path: cut_path(path),
            }))
        }
        Err(error) => Err(refused(path, &error)),
    }
}

/// Returns the files that stand in the folder at `path` whose names end in `ending`, in the order of their names, byte by byte.
///
/// # Errors
///
/// [`NotText`] of `no_file`, with the folder's path, where it holds none, and of `read_refused` where the system refuses to read it.
fn in_folder(path: &Path, ending: &str) -> Result<Vec<PathBuf>, NotText> {
    let entries = fs::read_dir(path).map_err(|error| refused(path, &error))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| refused(path, &error))?;
        let name = entry.file_name();
        let file = entry.path();
        if name.as_encoded_bytes().ends_with(ending.as_bytes()) && file.is_file() {
            files.push((name, file));
        }
    }
    if files.is_empty() {
        return Err(NotText::NoFile(NoFile {
            path: cut_path(path),
        }));
    }
    files.sort_by(|(one, _), (other, _)| one.as_encoded_bytes().cmp(other.as_encoded_bytes()));
    Ok(files.into_iter().map(|(_, file)| file).collect())
}

/// Returns the refusal of `path`, which the system refused to read, with what it said.
fn refused(path: &Path, error: &std::io::Error) -> NotText {
    NotText::ReadRefused(FileRefused {
        path: cut_path(path),
        why: error.to_string(),
    })
}
