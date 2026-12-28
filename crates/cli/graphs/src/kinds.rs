// SPDX-License-Identifier: Apache-2.0
//! The leaves of the first word `kinds` (project §4): `kinds lock`, which writes a project's lock file from what its workers' programs give, and `kinds list` and `kinds show`, which read the manifests that the check holds a document of a folder to.
//!
//! What they share: the folder that each works on, the one given or the one in which the program was started, which is refused as `no_file` where nothing stands there and as `invalid_argument` where a file does; and, for `kinds list` and `kinds show`, the manifests of the folder, those of its lock file as the check takes it. The build carries no manifest of the pack's kinds, so each manifest that the two read comes from the lock file.

pub(crate) mod list;
pub(crate) mod lock;
pub(crate) mod show;

use std::path::{Path, PathBuf};

use check::{LockFile, check_lock_file, parse};
use cli_project::LOCK_FILE;
use cli_runtime::{Expected, NotText, cut_path, one_folder};
use graphs::KindAndVersion;
use output::{DocumentRefused, ProgramRefusal};
use serde_json::{Map, Value};

use crate::lock_file::lock_text;

/// The first word of the three leaves, and its sentence in the tree.
pub const FIRST_WORD: (&str, &str) = (
    "kinds",
    "Write a project's lock file, and read the manifests that a folder's documents are checked against.",
);

/// What a kind with its version is to be, as a document writes one.
pub(crate) const KIND_FORM: &str =
    "a kind and its version, written `name@version`, such as `shop.refund@1`";

/// Returns the value of a kind with its version that `value` writes, as the reader judges it.
///
/// # Errors
///
/// What it is to be, where `value` is not written `name@version`.
pub(crate) fn kind_judged(value: &str) -> Result<Value, Expected> {
    KindAndVersion::written(value)
        .map(|_| Value::String(value.to_owned()))
        .ok_or_else(|| Expected(KIND_FORM.to_owned()))
}

/// Returns the folder that `args` gives as `folder`, read from the folder that `folder` gives where it is relative, or that folder itself where none is given, as the system resolves it.
///
/// # Errors
///
/// What [`one_folder`] refuses the folder as.
pub(crate) fn folder_of(
    args: &Map<String, Value>,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<PathBuf, ProgramRefusal> {
    one_folder(
        args.get("folder").and_then(Value::as_str).map(Path::new),
        folder,
    )
}

/// Returns the lock file of `folder` as the check takes it, or the lock file of no manifests where the folder holds none.
///
/// # Errors
///
/// `read_refused` or `file_unreadable` of a lock file that is not read as text, and `document_refused`, with the check's findings, of one that the check refuses.
pub(crate) fn held(folder: &Path) -> Result<LockFile, ProgramRefusal> {
    let Some(text) = lock_text(folder).map_err(NotText::refusal)? else {
        return Ok(LockFile::empty());
    };
    let file = cut_path(&folder.join(LOCK_FILE));
    parse(&text, Some(&file))
        .and_then(|parsed| check_lock_file(&parsed))
        .map_err(|findings| {
            ProgramRefusal::DocumentRefused(DocumentRefused {
                count: u32::try_from(findings.len()).unwrap_or(u32::MAX),
                findings,
            })
        })
}
