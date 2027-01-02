// SPDX-License-Identifier: Apache-2.0
//! A file that the caller names, read as text, in two steps: [`resolved`] reads its path from the folder that the program was started in where it is relative, and [`file_text`] or [`file_text_within`] reads its text, or says why it gives none, [`NotText`], by the details of command line §5's reasons; [`file_toml`] reads it so, and then as TOML, for the file that `--config` names and a project file. [`read_within`] reads a stream within a bound, for [`file_text_within`] and for a caller's own stream, such as standard input.
//!
//! A folder is `file_unreadable` of `folder`; a file that is not there, or a path through something that is no folder, `no_file`; any other refusal of the system's `read_refused`, with its words; and bytes that are not UTF-8 `file_unreadable` of `not_utf8`. A text that is no TOML is `file_unreadable` of `not_toml`, with where it stops being TOML: its line and its column, each counted from 1, the column in code points (types §3), a line ending, as the check's parser ends one, at a line feed, at a carriage return and the line feed after it, or at a carriage return alone; what the reader of TOML says there is not kept, since the place is the caller's to read. Each refusal holds the path as a line carries a text that the caller gave, by [`cut_path`]. The two steps are apart so that a caller may read the text on a thread of its own, and each caller says its own refusal of a relative path where the folder is gone; one that says `why` says [`NO_START_FOLDER`].

use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

use number::counted;
use output::{FileRefused, FileUnreadable, NoFile};
/// Exported again for the row's leaves, which read each path that the caller names by it.
pub use reach::resolved;

use super::cut_path;

/// What a refusal says as its `why` where [`resolved`] gives nothing, since the folder that the program was started in cannot be read: that, and what to do.
pub const NO_START_FOLDER: &str = "the folder that the program was started in cannot be read: start the program in a folder that is there, or give an absolute path where a path is taken";

/// Why a file that the caller names gives no text (command line §5): the details of the line's reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotText {
    /// It is not there, or the path to it is no folder's: `no_file`.
    NoFile(NoFile),
    /// The system refuses to read it: `read_refused`.
    ReadRefused(FileRefused),
    /// It is no text, since it is a folder or is not UTF-8, or, read as TOML, it is no TOML: `file_unreadable`.
    Unreadable(FileUnreadable),
}

/// Returns the text that the file at `path` holds.
///
/// # Errors
///
/// [`NotText`] of a folder, of a file that is not there, of one that the system refuses to read, and of one that is not UTF-8.
pub fn file_text(path: &Path) -> Result<String, NotText> {
    let mut bytes = Vec::new();
    opened(path)?
        .read_to_end(&mut bytes)
        .map_err(|error| refused(path, &error))?;
    utf8(path, bytes)
}

/// Returns the table that the file at `path` writes as TOML, its keys in the order in which they are written.
///
/// # Errors
///
/// [`NotText`] as [`file_text`] gives it, and of `file_unreadable` of `not_toml`, with the line and the column where the text stops being TOML.
pub fn file_toml(path: &Path) -> Result<toml::Table, NotText> {
    let text = file_text(path)?;
    toml::from_str::<toml::Table>(&text).map_err(|error| not_toml(path, &text, &error))
}

/// Returns why the file at `path`, whose text is `text`, is no TOML: where it stops being TOML, as `error` says, its line and its column each counted from 1, the column in code points.
fn not_toml(path: &Path, text: &str, error: &toml::de::Error) -> NotText {
    let offset = error.span().map_or(0, |span| span.start);
    let before = text.get(..offset).unwrap_or_default();
    let (mut line, mut column) = (1, 1);
    for (index, character) in before.char_indices() {
        match character {
            // The line feed after it ends the line.
            '\r' if text.as_bytes().get(index + 1) == Some(&b'\n') => {}
            '\n' | '\r' => {
                line += 1;
                column = 1;
            }
            _ => column += 1,
        }
    }
    NotText::Unreadable(FileUnreadable::NotToml {
        path: cut_path(path),
        line: counted(line),
        column: counted(column),
    })
}

/// Returns the text that the file at `path` holds, read as far as `most` bytes and one byte more, or none where it holds more than `most`.
///
/// # Errors
///
/// [`NotText`] of a folder, of a file that is not there, of one that the system refuses to read, and of one that is not UTF-8.
pub fn file_text_within(path: &Path, most: u64) -> Result<Option<String>, NotText> {
    match read_within(opened(path)?, most) {
        Ok(Some(bytes)) => utf8(path, bytes).map(Some),
        Ok(None) => Ok(None),
        Err(error) => Err(refused(path, &error)),
    }
}

/// Returns the bytes that `reader` holds, read as far as `most` bytes and one byte more, or none where it holds more than `most`: of a file, of standard input, or of any other stream that the caller names.
///
/// # Errors
///
/// What the system says where a read fails, whatever was read before it.
///
/// # Examples
///
/// ```
/// use kinegraph_cli_runtime::read_within;
///
/// assert_eq!(read_within(&b"four"[..], 4)?, Some(b"four".to_vec()));
/// assert_eq!(read_within(&b"five!"[..], 4)?, None);
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn read_within(reader: impl Read, most: u64) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader
        .take(most.saturating_add(1))
        .read_to_end(&mut bytes)?;
    let within = u64::try_from(bytes.len()).is_ok_and(|read| read <= most);
    Ok(within.then_some(bytes))
}

/// Returns the file at `path`, opened to be read.
///
/// # Errors
///
/// [`NotText`] of a folder, of a file that is not there, and of one that the system refuses to open.
fn opened(path: &Path) -> Result<File, NotText> {
    if path.is_dir() {
        let path = cut_path(path);
        return Err(NotText::Unreadable(FileUnreadable::Folder { path }));
    }
    File::open(path).map_err(|error| {
        if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) {
            NotText::NoFile(NoFile {
                path: cut_path(path),
            })
        } else {
            refused(path, &error)
        }
    })
}

/// Returns the text that `bytes`, read from the file at `path`, write.
///
/// # Errors
///
/// [`NotText`] of `file_unreadable`, where they are not UTF-8.
fn utf8(path: &Path, bytes: Vec<u8>) -> Result<String, NotText> {
    String::from_utf8(bytes).map_err(|_| {
        NotText::Unreadable(FileUnreadable::NotUtf8 {
            path: cut_path(path),
        })
    })
}

/// Returns the refusal of the file at `path`, which the system refused to read, with what it said.
fn refused(path: &Path, error: &std::io::Error) -> NotText {
    NotText::ReadRefused(FileRefused {
        path: cut_path(path),
        why: error.to_string(),
    })
}
