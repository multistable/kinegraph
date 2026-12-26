// SPDX-License-Identifier: Apache-2.0
//! The caller's files that a leaf reads and writes: an object that an option takes, as JSON text, `@<path>` or `@-` (command line §8), and the file that `--out` names, which holds the whole result (command line §10 item 5).
//!
//! An option's JSON text is judged with the leaf's words, as `invalid_argument` where it writes no object. A file is read as the leaf runs, once what it is told is judged: `no_file` where it is not there, `read_refused` where the system refuses it, `file_unreadable` where it is a folder or not UTF-8, and `invalid_argument` of the option where it holds no JSON object. A path is resolved from the folder that the program was started in, which is asked for only for a relative one, and a refusal holds it as the system resolves it, cut as a text that the caller gave is (command line §10 item 3).

use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use output::{FileRefused, FileUnreadable, InvalidArgument, NoFile, Out, ProgramRefusal};
use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};

/// What an option that takes an object is to be, said in each refusal of one.
const OBJECT: &str = "a JSON object: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input";

/// The word of an option that reads its object from standard input.
const INPUT: &str = "@-";

/// What the caller's side gives a leaf to read and write its files: the folder that the program was started in, asked for only for a relative path, and standard input.
pub struct Files<'f> {
    /// The folder that the program was started in, where the system says it.
    pub folder: &'f dyn Fn() -> Option<PathBuf>,
    /// Standard input.
    pub input: &'f mut dyn Read,
}

/// An object that an option gives, as its words write it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Object {
    /// The object that its JSON text writes.
    Given(Map<String, Value>),
    /// A file that holds it, by the path as it is written.
    File(PathBuf),
    /// Standard input, which holds it.
    Input,
}

impl Object {
    /// Returns the object that `value`, the value of the option of `member`, gives.
    ///
    /// # Errors
    ///
    /// `invalid_argument` of the option where `value` is no `@` form and its JSON text writes no object.
    pub fn of(member: &str, value: &str) -> Result<Self, ProgramRefusal> {
        if value == INPUT {
            return Ok(Self::Input);
        }
        if let Some(path) = value.strip_prefix('@') {
            return Ok(Self::File(PathBuf::from(path)));
        }
        object(value)
            .map(Self::Given)
            .ok_or_else(|| invalid(member))
    }

    /// Returns the object, read from its file or from standard input where it is there, for the option of `member`.
    ///
    /// # Errors
    ///
    /// `no_file`, `read_refused` or `file_unreadable` of a file that cannot be read as text, and `invalid_argument` of the option where what is read is no JSON object.
    pub fn read(
        self,
        member: &str,
        files: &mut Files<'_>,
    ) -> Result<Map<String, Value>, ProgramRefusal> {
        let text = match self {
            Self::Given(object) => return Ok(object),
            Self::File(named) => text(&resolved(&named, files.folder)?)?,
            Self::Input => {
                let mut bytes = Vec::new();
                if let Err(error) = files.input.read_to_end(&mut bytes) {
                    let why = error.to_string();
                    let path = INPUT.to_owned();
                    return Err(ProgramRefusal::ReadRefused(FileRefused { path, why }));
                }
                let path = INPUT.to_owned();
                String::from_utf8(bytes)
                    .map_err(|_| ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 { path }))?
            }
        };
        object(&text).ok_or_else(|| invalid(member))
    }
}

/// Writes `result`, a leaf's whole result, as one JSON value to the file that `named` names, and returns what the line's `result` holds in its place: the file as the system resolves it, how many bytes it holds, and their digest.
///
/// # Errors
///
/// `write_refused` where the system refuses to write the file, or the folder that the program was started in, which a relative path is resolved from, cannot be read; `no_file` names no file to write.
pub fn written_out(
    named: &Path,
    result: &Value,
    folder: &dyn Fn() -> Option<PathBuf>,
) -> Result<Out, ProgramRefusal> {
    let refused = |path: &Path, why: String| {
        let path = cli_runtime::cut(&path.to_string_lossy());
        ProgramRefusal::WriteRefused(FileRefused { path, why })
    };
    let path = if named.is_absolute() {
        named.to_owned()
    } else {
        let folder = folder().ok_or_else(|| {
            refused(
                named,
                "the folder that the program was started in cannot be read".to_owned(),
            )
        })?;
        folder.join(named)
    };
    let bytes = result.to_string().into_bytes();
    std::fs::write(&path, &bytes).map_err(|error| refused(&path, error.to_string()))?;
    let digest: String = (Sha256::digest(&bytes).iter())
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect();
    Ok(Out {
        out: cli_runtime::cut(&path.to_string_lossy()),
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        sha256: format!("sha256:{digest}"),
    })
}

/// Returns the object that `text` writes as JSON, or none where it writes no object.
fn object(text: &str) -> Option<Map<String, Value>> {
    match serde_json::from_str(text) {
        Ok(Value::Object(object)) => Some(object),
        Ok(
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_),
        )
        | Err(_) => None,
    }
}

/// Returns the refusal of the option of `member`, whose value gives no object.
fn invalid(member: &str) -> ProgramRefusal {
    ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: format!("--{}", member.replace('_', "-")),
        expected: OBJECT.to_owned(),
        valid: None,
    })
}

/// Returns the file that `named` names, as the system resolves it from the folder that the program was started in.
///
/// # Errors
///
/// `no_file` where the path is relative and that folder cannot be read.
fn resolved(named: &Path, folder: &dyn Fn() -> Option<PathBuf>) -> Result<PathBuf, ProgramRefusal> {
    if named.is_absolute() {
        return Ok(named.to_owned());
    }
    let folder = folder().ok_or_else(|| {
        ProgramRefusal::NoFile(NoFile {
            path: written(named),
        })
    })?;
    Ok(folder.join(named))
}

/// Returns the text that the file at `path` holds.
///
/// # Errors
///
/// `file_unreadable` of a folder, `no_file`, `read_refused`, and `file_unreadable` of a file that is not UTF-8.
fn text(path: &Path) -> Result<String, ProgramRefusal> {
    if path.is_dir() {
        let path = written(path);
        return Err(ProgramRefusal::FileUnreadable(FileUnreadable::Folder {
            path,
        }));
    }
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Err(ProgramRefusal::NoFile(NoFile {
                path: written(path),
            }));
        }
        Err(error) => {
            let (path, why) = (written(path), error.to_string());
            return Err(ProgramRefusal::ReadRefused(FileRefused { path, why }));
        }
    };
    String::from_utf8(bytes).map_err(|_| {
        ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 {
            path: written(path),
        })
    })
}

/// Returns `path` as a refusal holds it: cut as a text that the caller gave is.
fn written(path: &Path) -> String {
    cli_runtime::cut(&path.to_string_lossy())
}
