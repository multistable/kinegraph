// SPDX-License-Identifier: Apache-2.0
//! What `dev` reads of the folder before it makes anything (project §5): the one folder that it takes, the project file, and whether the folder holds a document, so that a folder that is no project is refused with nothing made for it.

use std::fs;
use std::path::{Path, PathBuf};

use cli_runtime::{cut_path, one_folder};
use output::{NoFile, ProgramRefusal};
use serde_json::{Map, Value};

/// How a document's name ends, by which a leaf takes it from a folder (command line §8).
pub(crate) const DOCUMENT: &str = ".workflow.json";

/// The project's folder, read before `dev` makes anything.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    /// The folder, as the system resolves it.
    pub folder: PathBuf,
}

/// Returns the folder that `args` name, a relative path read from the folder that `started` gives, or that folder where they name none, once it is read as `dev` reads it before it makes anything.
///
/// # Errors
///
/// What the one folder is refused as (command line §8); what the project file is refused as (project §2); and `no_file`, with the folder's path, where it holds no document.
pub fn read(
    args: &Map<String, Value>,
    started: &dyn Fn() -> Option<PathBuf>,
) -> Result<Read, ProgramRefusal> {
    let named = args.get("folder").and_then(Value::as_str).map(Path::new);
    let folder = one_folder(named, started)?;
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
        let named = (entry.file_name().to_str()).is_some_and(|name| name.ends_with(DOCUMENT));
        named && fs::metadata(entry.path()).is_ok_and(|metadata| metadata.is_file())
    })
}
