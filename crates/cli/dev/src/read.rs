// SPDX-License-Identifier: Apache-2.0
//! What `dev` reads of the folder before it makes anything (project §5): the one folder that it takes, before it reads its settings, since its store's file lies there where no setting names it; then, once the settings are read, the project file, and whether the folder holds a document, so that a folder that is no project is refused with nothing made for it. The folder's documents are taken by the code by which `check` takes a folder's (command line §8), so that `dev` refuses a folder that holds none, or that the system refuses to list, as `check` refuses it.

use std::path::{Path, PathBuf};

use cli_project::DOCUMENT_ENDING;
use cli_runtime::{NotText, one_folder, read_taken};
use output::ProgramRefusal;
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
/// What the project file is refused as (project §2); and, as `check` of the folder refuses it (command line §8), `no_file`, with the folder's path, where it holds no document, and `read_refused`, with the folder's path and what the system said, where the system refuses to list it.
pub fn read(folder: PathBuf) -> Result<Read, ProgramRefusal> {
    cli_project::project(&folder)?;
    // That the folder holds a document is all that is asked of it here: no document is read.
    read_taken(
        std::slice::from_ref(&folder),
        DOCUMENT_ENDING,
        &|| None,
        &mut |_| Ok(()),
    )
    .map_err(NotText::refusal)?;
    Ok(Read { folder })
}
