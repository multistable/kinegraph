// SPDX-License-Identifier: Apache-2.0
//! The caller's files that a leaf reads and writes: an object that an option takes, as JSON text, `@<path>` or `@-` (command line §8), and the file that `--out` names, which holds the whole result (command line §10 item 5).
//!
//! An option's JSON text is judged with the leaf's words, as `invalid_argument` where it writes no object. A file is read as the leaf runs, once what it is told is judged: `no_file` where it is not there, `read_refused` where the system refuses it, `file_unreadable` where it is a folder or not UTF-8, and `invalid_argument` of the option where it holds no JSON object, or more than 2,097,152 bytes, the bound of a call's body (API §1), of which no more than one past the bound is read. A file and standard input are each read on a thread of their own, so that the leaf's time ends a read that does not end (command line §7). A path is resolved from the folder that the program was started in, which is asked for only for a relative one, and a refusal holds it as the system resolves it, cut as a text that the caller gave is (command line §10 item 3).

use std::ffi::OsString;
use std::io::{ErrorKind, Read as _};
use std::path::{Path, PathBuf};

use cli_runtime::Expected;
use output::{FileRefused, FileUnreadable, InvalidArgument, NoFile, Out, ProgramRefusal};
use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};

/// What an option that takes an object is to be, said in each refusal of one.
const OBJECT: &str = "a JSON object: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input";

/// What an option that takes an object is to be, said in the refusal of a file or standard input that holds more than [`BOUND`] bytes.
const TOO_LONG: &str = "a JSON object of 2,097,152 bytes at most, the bound of a call's body";

/// The most bytes that an object read from a file or standard input holds: the bound of a call's body (API §1).
const BOUND: u64 = 2_097_152;

/// The word of an option that reads its object from standard input.
const INPUT: &str = "@-";

/// What the caller's side gives a leaf to read and write its files: the folder that the program was started in, asked for only for a relative path, and standard input, which is read once, on a thread of its own.
pub struct Files<'f> {
    /// The folder that the program was started in, where the system says it.
    pub folder: &'f dyn Fn() -> Option<PathBuf>,
    /// Standard input, until an option reads it.
    pub input: Option<Box<dyn std::io::Read + Send>>,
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
            .ok_or_else(|| invalid(member, OBJECT))
    }

    /// Returns the value of an option that takes an object, as the reader judges it as it reads its word: `value` as it is written, where it is an `@` form or a JSON object's text.
    ///
    /// # Errors
    ///
    /// What such an option is to be, where `value` is neither.
    pub fn form(value: &str) -> Result<Value, Expected> {
        let written = value.starts_with('@') || object(value).is_some();
        if written {
            Ok(Value::String(value.to_owned()))
        } else {
            Err(Expected(OBJECT.to_owned()))
        }
    }

    /// Returns the object, read from its file or from standard input where it is there, for the option of `member`.
    ///
    /// # Errors
    ///
    /// `no_file`, `read_refused` or `file_unreadable` of a file that cannot be read as text, and `invalid_argument` of the option where what is read is no JSON object or holds more than 2,097,152 bytes.
    pub async fn read(
        self,
        member: &str,
        files: &mut Files<'_>,
    ) -> Result<Map<String, Value>, ProgramRefusal> {
        let read = match self {
            Self::Given(object) => return Ok(object),
            Self::File(named) => {
                let path = resolved(&named, files.folder)?;
                apart(written(&path), move || text(&path)).await
            }
            Self::Input => {
                let input = files.input.take();
                apart(INPUT.to_owned(), move || input_text(input)).await
            }
        };
        match read? {
            Read::Text(text) => object(&text).ok_or_else(|| invalid(member, OBJECT)),
            Read::Past => Err(invalid(member, TOO_LONG)),
        }
    }
}

/// Writes `result`, a leaf's whole result, as one JSON value to the file that `named` names, written first beside it, in its folder, and then renamed over it, so that a write that stops leaves an earlier file as it was; and returns what the line's `result` holds in its place: the file as the system resolves it, whole, how many bytes it holds, and their digest (command line §10 item 5).
///
/// # Errors
///
/// `write_refused`, and no other reason, where the system refuses to write the file, or the folder that the program was started in, which a relative path is resolved from, cannot be read.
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
    let Some(name) = path.file_name() else {
        return Err(refused(&path, "the path names no file".to_owned()));
    };
    let mut beside = OsString::from(".");
    beside.push(name);
    beside.push(format!(".{}.part", std::process::id()));
    let beside = path.with_file_name(beside);
    let written = std::fs::write(&beside, &bytes).and_then(|()| std::fs::rename(&beside, &path));
    if let Err(error) = written {
        let _left = std::fs::remove_file(&beside);
        return Err(refused(&path, error.to_string()));
    }
    let digest = graphs::digits_of(Sha256::digest(&bytes).into());
    Ok(Out {
        out: path.to_string_lossy().into_owned(),
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        sha256: format!("sha256:{digest}"),
    })
}

/// Returns the object that `text` writes as JSON, read as deep as anything read nests (bounds §1), or none where it writes no object.
fn object(text: &str) -> Option<Map<String, Value>> {
    nesting::read_json(text.as_bytes()).ok()
}

/// What a file or standard input holds, read as far as [`BOUND`] and one byte more.
enum Read {
    /// Its text, within the bound.
    Text(String),
    /// More than the bound.
    Past,
}

/// Returns what `read` gives, run on a thread of its own, so that the leaf's time ends a read that does not end.
///
/// # Errors
///
/// What `read` refuses, and `read_refused` of `path`, as a refusal holds it, where the thread is lost.
async fn apart(
    path: String,
    read: impl FnOnce() -> Result<Read, ProgramRefusal> + Send + 'static,
) -> Result<Read, ProgramRefusal> {
    tokio::task::spawn_blocking(read)
        .await
        .unwrap_or_else(|lost| {
            Err(ProgramRefusal::ReadRefused(FileRefused {
                path,
                why: lost.to_string(),
            }))
        })
}

/// Returns what `input`, standard input where no option read it before, holds.
///
/// # Errors
///
/// `read_refused` where the system refuses it, or another option read it, and `file_unreadable` where it is not UTF-8.
fn input_text(input: Option<Box<dyn std::io::Read + Send>>) -> Result<Read, ProgramRefusal> {
    let refused = |why: String| {
        ProgramRefusal::ReadRefused(FileRefused {
            path: INPUT.to_owned(),
            why,
        })
    };
    let input = input.ok_or_else(|| refused("another option read standard input".to_owned()))?;
    let bytes = bounded(input).map_err(|error| refused(error.to_string()))?;
    let path = INPUT.to_owned();
    bytes.map_or(Ok(Read::Past), |bytes| {
        String::from_utf8(bytes)
            .map(Read::Text)
            .map_err(|_| ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 { path }))
    })
}

/// Returns the bytes that `reader` holds, read as far as [`BOUND`] and one byte more, or none where it holds more than the bound.
///
/// # Errors
///
/// What the system says where it refuses the read.
fn bounded(reader: impl std::io::Read) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader.take(BOUND + 1).read_to_end(&mut bytes)?;
    let within = u64::try_from(bytes.len()).is_ok_and(|read| read <= BOUND);
    Ok(within.then_some(bytes))
}

/// Returns the refusal of the option of `member`, whose value gives no object, with `expected`, what it is to be.
fn invalid(member: &str, expected: &str) -> ProgramRefusal {
    ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: format!("--{}", member.replace('_', "-")),
        expected: expected.to_owned(),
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

/// Returns the text that the file at `path` holds, read as far as [`BOUND`] and one byte more.
///
/// # Errors
///
/// `file_unreadable` of a folder, `no_file`, `read_refused`, and `file_unreadable` of a file that is not UTF-8.
fn text(path: &Path) -> Result<Read, ProgramRefusal> {
    if path.is_dir() {
        let path = written(path);
        return Err(ProgramRefusal::FileUnreadable(FileUnreadable::Folder {
            path,
        }));
    }
    let refused = |error: std::io::Error| {
        let (path, why) = (written(path), error.to_string());
        ProgramRefusal::ReadRefused(FileRefused { path, why })
    };
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            return Err(ProgramRefusal::NoFile(NoFile {
                path: written(path),
            }));
        }
        Err(error) => return Err(refused(error)),
    };
    let Some(bytes) = bounded(file).map_err(refused)? else {
        return Ok(Read::Past);
    };
    String::from_utf8(bytes).map(Read::Text).map_err(|_| {
        ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 {
            path: written(path),
        })
    })
}

/// Returns `path` as a refusal holds it: cut as a text that the caller gave is.
fn written(path: &Path) -> String {
    cli_runtime::cut(&path.to_string_lossy())
}
