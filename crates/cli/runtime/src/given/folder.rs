// SPDX-License-Identifier: Apache-2.0
//! The files that a leaf takes of the paths that it is given (command line §8): a path names a file or a folder. A file is taken whatever its name. Of a folder, the files that stand in it whose names end in the leaf's own ending, `.workflow.json` for documents and `.scenario.json` for scenarios, and none of a folder beneath it, each in the order of their names, byte by byte; a folder that stands in it is no file, whatever its name. Given no path, the leaf works on the folder in which the program was started. A file that two paths give is taken once, where it first comes: two paths give one file where the system resolves both to one path, through a symbolic link or `..` too.
//!
//! An empty path is refused as `invalid_argument` as its word is read, by [`path_judged`].
//!
//! Every path is read before anything is judged, in the order given: each file that a path gives is handed to the leaf to read before the next path is taken, so the first that is refused, in that order, refuses them all. A path is refused as `no_file` where nothing stands there, or where a path goes through a file as though it were a folder, with the path as the system resolves it, and where a folder holds none of the files that the leaf takes of it, with the folder's path as the system resolves it; as `read_refused` where the system refuses to read it, with what it said, and, of a folder that the system refuses to list, with the folder's path as the system resolves it; and an entry of a folder that the system refuses to say anything of, in its place among the folder's files, is refused as its path given by itself is. A relative path, or none, where the folder that the program was started in cannot be read is `no_file` of the path as it was given, `.` for none. Each path is held as a line carries a text that the caller gave, by [`cut_path`]. [`NotText::refusal`] makes the leaf's refusal of what was not read.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use output::{FileRefused, NoFile, ProgramRefusal};
use serde_json::Value;

use super::cut_path;
use super::file::{NotText, resolved};
use crate::Expected;

/// What a path that a leaf takes is to be: an empty path is refused (command line §8).
const PATH_FORM: &str = "a path that is not empty";

/// Returns the value of a path that a leaf takes, as its word `value` is written, where it is not empty (command line §8).
///
/// # Errors
///
/// What a path is to be, where `value` is empty, which the reader refuses as `invalid_argument` in the word's place.
pub fn path_judged(value: &str) -> Result<Value, Expected> {
    if value.is_empty() {
        return Err(Expected(PATH_FORM.to_owned()));
    }
    Ok(Value::String(value.to_owned()))
}

impl NotText {
    /// Returns the leaf's refusal of a file that gives no text, by the line's reason (command line §5): `no_file`, `read_refused` or `file_unreadable`.
    #[must_use]
    pub fn refusal(self) -> ProgramRefusal {
        match self {
            Self::NoFile(no_file) => ProgramRefusal::NoFile(no_file),
            Self::ReadRefused(refused) => ProgramRefusal::ReadRefused(refused),
            Self::Unreadable(details) => ProgramRefusal::FileUnreadable(details),
        }
    }
}

/// Hands `read` each file that a leaf takes of `paths`, in their order, each once: a file as it is, and of a folder the files in it whose names end in `ending`, in the order of their names, byte by byte; of no path, the folder that `folder` gives, the one in which the program was started, which is asked for only where a path is relative or none is given. Each file of a path is handed to `read` before the next path is taken.
///
/// # Errors
///
/// [`NotText`] of the first, in that order, that is refused: of a path, `no_file` where nothing stands there, or where a folder holds none of the files that the leaf takes of it, and `read_refused` where the system refuses to read it, or to say anything of an entry of a folder; or what `read` met.
pub fn read_taken(
    paths: &[PathBuf],
    ending: &str,
    folder: &dyn Fn() -> Option<PathBuf>,
    read: &mut dyn FnMut(&Path) -> Result<(), NotText>,
) -> Result<(), NotText> {
    let mut seen: Vec<PathBuf> = Vec::new();
    if paths.is_empty() {
        let started = folder().ok_or_else(|| {
            NotText::NoFile(NoFile {
                path: cut_path(Path::new(".")),
            })
        })?;
        return read_once(of_path(&started, ending)?, &mut seen, read);
    }
    for named in paths {
        let Some(path) = resolved(named, folder) else {
            return Err(NotText::NoFile(NoFile {
                path: cut_path(named),
            }));
        };
        read_once(of_path(&path, ending)?, &mut seen, read)?;
    }
    Ok(())
}

/// Hands `read` each file that a leaf takes of the folder at `path`, as [`read_taken`] takes a folder's, but none, and no refusal, where the folder holds none of them: of `releases plan` and `releases deploy`, a folder's scenarios (command line §8).
///
/// # Errors
///
/// [`NotText`] of `read_refused` where the system refuses to read the folder, or to say anything of an entry of it; or what `read` met.
pub fn read_in_folder(
    path: &Path,
    ending: &str,
    read: &mut dyn FnMut(&Path) -> Result<(), NotText>,
) -> Result<(), NotText> {
    read_once(files_in(path, ending)?, &mut Vec::new(), read)
}

/// Returns the path that the system resolves `path` to, through each link and `..`, by which two paths are known to give one file or one folder; or `path` itself where the system resolves it to none.
#[must_use]
pub fn same_file(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_owned())
}

/// Hands `read` each of `files`, in their order, whose file is none of `seen`, the files that the system resolved those handed before to, and keeps its file among them; each is a file, or the refusal of an entry of a folder that the system refuses to say anything of.
///
/// # Errors
///
/// The first refusal among `files`, or what `read` met of a file before it, whichever comes first.
fn read_once(
    files: Vec<Result<PathBuf, NotText>>,
    seen: &mut Vec<PathBuf>,
    read: &mut dyn FnMut(&Path) -> Result<(), NotText>,
) -> Result<(), NotText> {
    for file in files {
        let file = file?;
        let same = same_file(&file);
        if !seen.contains(&same) {
            read(&file)?;
            seen.push(same);
        }
    }
    Ok(())
}

/// Returns what a leaf takes of `path`, as the system resolves it: itself where it is no folder, and otherwise what [`in_folder`] takes of it.
///
/// # Errors
///
/// [`NotText`] of `no_file` where nothing stands at `path`, or the folder holds no such file, and of `read_refused` where the system refuses to read it.
fn of_path(path: &Path, ending: &str) -> Result<Vec<Result<PathBuf, NotText>>, NotText> {
    match standing(path)? {
        Some(metadata) if metadata.is_dir() => in_folder(path, ending),
        Some(_) => Ok(vec![Ok(path.to_owned())]),
        None => Err(NotText::NoFile(NoFile {
            path: cut_path(path),
        })),
    }
}

/// Returns what the system says stands at `path`, following each link: none where nothing stands there, or where the path goes through a file as though it were a folder.
///
/// # Errors
///
/// [`NotText`] of `read_refused` where the system refuses to say, with what it said.
fn standing(path: &Path) -> Result<Option<fs::Metadata>, NotText> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(None)
        }
        Err(error) => Err(refused(path, &error)),
    }
}

/// Returns the files that stand in the folder at `path` whose names end in `ending`, in the order of their names, byte by byte, by what the system says of each entry, following each link: a file is taken, and neither a folder nor an entry where nothing stands is; where the system refuses to say, the entry stands in its place as the refusal of its path given by itself.
///
/// # Errors
///
/// [`NotText`] of `no_file`, with the folder's path as the system resolves it, where it holds none, and of `read_refused`, with that path too, where the system refuses to read it.
fn in_folder(path: &Path, ending: &str) -> Result<Vec<Result<PathBuf, NotText>>, NotText> {
    let files = files_in(path, ending)?;
    if files.is_empty() {
        return Err(NotText::NoFile(NoFile {
            path: cut_path(&same_file(path)),
        }));
    }
    Ok(files)
}

/// Returns the files that stand in the folder at `path` whose names end in `ending`, as [`in_folder`] takes them, and none where it holds none.
///
/// # Errors
///
/// [`NotText`] of `read_refused`, with the folder's path as the system resolves it, where the system refuses to read the folder.
fn files_in(path: &Path, ending: &str) -> Result<Vec<Result<PathBuf, NotText>>, NotText> {
    let entries = fs::read_dir(path).map_err(|error| refused(&same_file(path), &error))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| refused(&same_file(path), &error))?;
        let name = entry.file_name();
        if !name.as_encoded_bytes().ends_with(ending.as_bytes()) {
            continue;
        }
        let file = entry.path();
        match standing(&file) {
            Ok(Some(metadata)) if metadata.is_file() => files.push((name, Ok(file))),
            Ok(_) => {}
            Err(refusal) => files.push((name, Err(refusal))),
        }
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
