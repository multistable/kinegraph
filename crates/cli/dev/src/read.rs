// SPDX-License-Identifier: Apache-2.0
//! What `dev` reads of the folder before it makes anything (project §5): the one folder that it takes, before it reads its settings, since its store's file lies there where no setting names it; then, once the settings are read, the project file, and whether the folder holds a document, so that a folder that is no project is refused with nothing made for it.

use std::fs;
use std::path::{Path, PathBuf};

use cli_project::DOCUMENT_ENDING;
use cli_runtime::{cut_path, one_folder};
use output::{NoFile, ProgramRefusal};
use serde_json::{Map, Value};

/// The project's folder, read before `dev` makes anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    /// The folder, as the system resolves it.
    pub folder: PathBuf,
}

/// Returns the folder that `args` name, a relative path read from the folder that `started` gives, or that folder where they name none, as the system resolves it: the project's folder, in which `dev` keeps its store where no setting names its file. A folder that `dev` cannot take refuses it before its settings are judged.
///
/// # Errors
///
/// What the one folder is refused as (command line §8).
pub fn folder(
    args: &Map<String, Value>,
    started: &dyn Fn() -> Option<PathBuf>,
) -> Result<PathBuf, ProgramRefusal> {
    let named = args.get("folder").and_then(Value::as_str).map(Path::new);
    one_folder(named, started)
}

/// Returns `folder`, the project's folder as [`folder`] gives it, once it is read as `dev` reads it before it makes anything.
///
/// # Errors
///
/// What the project file is refused as (project §2); and `no_file`, with the folder's path, where it holds no document.
pub fn read(folder: PathBuf) -> Result<Read, ProgramRefusal> {
    cli_project::project(&folder)?;
    if !holds_a_document(&folder) {
        return Err(ProgramRefusal::NoFile(NoFile {
            path: cut_path(&folder),
        }));
    }
    Ok(Read { folder })
}

/// Returns whether `folder` holds a file whose name ends as a document's does.
fn holds_a_document(folder: &Path) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let named =
            (entry.file_name().to_str()).is_some_and(|name| name.ends_with(DOCUMENT_ENDING));
        named && fs::metadata(entry.path()).is_ok_and(|metadata| metadata.is_file())
    })
}
