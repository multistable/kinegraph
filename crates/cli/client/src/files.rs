// SPDX-License-Identifier: Apache-2.0
//! The caller's files that a leaf reads and writes: an object or any JSON value that an option takes, as JSON text, `@<path>` or `@-` (command line §8), and the file that `--out` names, which holds the whole result (command line §10 item 5).
//!
//! An option's JSON text is judged with the leaf's words, as `invalid_argument` where it writes no value of the form that the option takes. A file is read as the leaf runs, once what it is told is judged: `no_file` where it is not there, `read_refused` where the system refuses it, `file_unreadable` where it is a folder or not UTF-8, and `invalid_argument` of the option where it holds no JSON value of the form that the option takes, or more than 2,097,152 bytes, the bound of a call's body (API §1), of which no more than one past the bound is read. A file and standard input are each read on a thread of their own, so that the leaf's time ends a read that does not end (command line §7). A path is resolved from the folder that the program was started in, which is asked for only for a relative one, and a refusal holds it as the system resolves it, cut as a text that the caller gave is (command line §10 item 3).

use std::path::{Path, PathBuf};

use cli_runtime::{Expected, NotText};
use output::{FileRefused, FileUnreadable, InvalidArgument, NoFile, Out, ProgramRefusal};
use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};

/// What the description of an option that takes an object says of what it takes, as the sentence that ends the option's own: the same three forms that a refusal of such an option says.
pub const OBJECT_DESCRIBED: &str = "An object: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input.";

/// What the description of an option that takes any JSON value says of what it takes, as the sentence that ends the option's own: the same three forms that a refusal of such an option says.
pub const ANY_VALUE_DESCRIBED: &str = "Any JSON value: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input.";

/// A form of JSON value that an option takes.
pub trait Form: Sized {
    /// What a value of the form is called in a refusal of an option that takes one.
    const NAMED: &'static str;

    /// Returns the value of the form that `text` writes as JSON, read as deep as anything read nests (bounds §1), or none where it writes none.
    fn of_json(text: &str) -> Option<Self>;
}

impl Form for Map<String, Value> {
    const NAMED: &'static str = "a JSON object";

    fn of_json(text: &str) -> Option<Self> {
        nesting::read_json(text.as_bytes()).ok()
    }
}

impl Form for Value {
    const NAMED: &'static str = "a JSON value";

    fn of_json(text: &str) -> Option<Self> {
        nesting::read_json(text.as_bytes()).ok()
    }
}

/// Returns what an option that takes a value of the form `T` is to be, said in each refusal of one.
fn expected<T: Form>() -> String {
    format!(
        "{}: its JSON text, `@` and the path of a file that holds it, or `@-` to read it from standard input",
        T::NAMED
    )
}

/// Returns what an option that takes a value of the form `T` is to be, said in the refusal of a file or standard input that holds more than [`BOUND`] bytes.
fn too_long<T: Form>() -> String {
    format!(
        "{} of 2,097,152 bytes at most, the bound of a call's body",
        T::NAMED
    )
}

/// The most bytes that a value read from a file or standard input holds: the bound of a call's body (API §1).
const BOUND: u64 = access::LONGEST_BODY as u64;

/// The word of an option that reads its value from standard input.
const INPUT: &str = "@-";

/// What the caller's side gives a leaf to read and write its files: the folder that the program was started in, asked for only for a relative path, and standard input, which is read once, on a thread of its own.
pub struct Files<'f> {
    /// The folder that the program was started in, where the system says it.
    pub folder: &'f dyn Fn() -> Option<PathBuf>,
    /// Standard input, until an option reads it.
    pub input: Option<Box<dyn std::io::Read + Send>>,
}

/// A JSON value of the form `T` that an option gives, as its words write it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Written<T> {
    /// The value that its JSON text writes.
    Given(T),
    /// A file that holds it, by the path as it is written.
    File(PathBuf),
    /// Standard input, which holds it.
    Input,
}

/// An object that an option gives, as its words write it.
pub type Object = Written<Map<String, Value>>;

/// A JSON value of any form that an option gives, as its words write it: a text is its JSON text, in its quotes.
pub type AnyValue = Written<Value>;

impl<T: Form> Written<T> {
    /// Returns the value that `value`, the value of the option of `member`, gives.
    ///
    /// # Errors
    ///
    /// `invalid_argument` of the option where `value` is no `@` form and its JSON text writes no value of the form.
    pub fn of(member: &str, value: &str) -> Result<Self, ProgramRefusal> {
        if value == INPUT {
            return Ok(Self::Input);
        }
        if let Some(path) = value.strip_prefix('@') {
            return Ok(Self::File(PathBuf::from(path)));
        }
        T::of_json(value)
            .map(Self::Given)
            .ok_or_else(|| invalid(member, expected::<T>()))
    }

    /// Returns the value of an option that takes a value of the form, as the reader judges it as it reads its word: `value` as it is written, where it is an `@` form or the JSON text of such a value.
    ///
    /// # Errors
    ///
    /// What such an option is to be, where `value` is neither.
    pub fn form(value: &str) -> Result<Value, Expected> {
        let written = value.starts_with('@') || T::of_json(value).is_some();
        if written {
            Ok(Value::String(value.to_owned()))
        } else {
            Err(Expected(expected::<T>()))
        }
    }

    /// Returns the value, read from its file or from standard input where it is there, for the option of `member`.
    ///
    /// # Errors
    ///
    /// `no_file`, `read_refused` or `file_unreadable` of a file that cannot be read as text, and `invalid_argument` of the option where what is read is no JSON value of the form or holds more than 2,097,152 bytes.
    pub async fn read(self, member: &str, files: &mut Files<'_>) -> Result<T, ProgramRefusal> {
        let read = match self {
            Self::Given(value) => return Ok(value),
            Self::File(named) => {
                let path = resolved(&named, files.folder)?;
                apart(cli_runtime::cut_path(&path), move || text(&path)).await
            }
            Self::Input => {
                let input = files.input.take();
                apart(INPUT.to_owned(), move || input_text(input)).await
            }
        };
        match read? {
            Read::Text(text) => T::of_json(&text).ok_or_else(|| invalid(member, expected::<T>())),
            Read::Past => Err(invalid(member, too_long::<T>())),
        }
    }
}

/// Writes `result`, a leaf's whole result, as one JSON value to the file that `named` names, and returns what the line's `result` holds in its place: the file as the system resolves it, whole, how many bytes it holds, and their SHA-256 (command line §10 item 5). A write that stops leaves the file cut short, and the line says so where the system does.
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
        let path = cli_runtime::cut_path(path);
        ProgramRefusal::WriteRefused(FileRefused { path, why })
    };
    let path = cli_runtime::resolved(named, folder).ok_or_else(|| {
        refused(
            named,
            "the folder that the program was started in cannot be read".to_owned(),
        )
    })?;
    let bytes = result.to_string().into_bytes();
    std::fs::write(&path, &bytes).map_err(|error| refused(&path, error.to_string()))?;
    let digest = graphs::digits_of(Sha256::digest(&bytes).into());
    Ok(Out {
        out: path.to_string_lossy().into_owned(),
        bytes: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        sha256: format!("sha256:{digest}"),
    })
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
    let bytes =
        cli_runtime::read_within(input, BOUND).map_err(|error| refused(error.to_string()))?;
    let path = INPUT.to_owned();
    bytes.map_or(Ok(Read::Past), |bytes| {
        String::from_utf8(bytes)
            .map(Read::Text)
            .map_err(|_| ProgramRefusal::FileUnreadable(FileUnreadable::NotUtf8 { path }))
    })
}

/// Returns the refusal of the option of `member`, whose value gives none of the form that it takes, with `expected`, what it is to be.
fn invalid(member: &str, expected: String) -> ProgramRefusal {
    ProgramRefusal::InvalidArgument(InvalidArgument {
        argument: format!("--{}", member.replace('_', "-")),
        expected,
        valid: None,
    })
}

/// Returns the file that `named` names, as the system resolves it from the folder that the program was started in.
///
/// # Errors
///
/// `no_file` where the path is relative and that folder cannot be read.
fn resolved(named: &Path, folder: &dyn Fn() -> Option<PathBuf>) -> Result<PathBuf, ProgramRefusal> {
    cli_runtime::resolved(named, folder).ok_or_else(|| {
        ProgramRefusal::NoFile(NoFile {
            path: cli_runtime::cut_path(named),
        })
    })
}

/// Returns the text that the file at `path` holds, read as far as [`BOUND`] and one byte more.
///
/// # Errors
///
/// `file_unreadable` of a folder, `no_file`, `read_refused`, and `file_unreadable` of a file that is not UTF-8.
fn text(path: &Path) -> Result<Read, ProgramRefusal> {
    match cli_runtime::file_text_within(path, BOUND) {
        Ok(Some(text)) => Ok(Read::Text(text)),
        Ok(None) => Ok(Read::Past),
        Err(NotText::NoFile(no_file)) => Err(ProgramRefusal::NoFile(no_file)),
        Err(NotText::ReadRefused(refused)) => Err(ProgramRefusal::ReadRefused(refused)),
        Err(NotText::Unreadable(details)) => Err(ProgramRefusal::FileUnreadable(details)),
    }
}
