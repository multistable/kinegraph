// SPDX-License-Identifier: Apache-2.0
//! A credential, read from a variable's text or a file, and judged.
//!
//! A credential is what its variable or its file holds, less the white space around it, and is none where what is left is empty, not UTF-8, longer than the bound that its caller gives, or holds white space inside or a control character. The white space around it is left out first, and then it is judged in that order, empty, not UTF-8, too long, white space inside, a control character, and the first that holds is why it is none. White space is what Python's `str.isspace` takes: Rust's own, and the four separators from U+001C to U+001F.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::PathBuf;

/// Where a credential is read: the text of a variable, or a file that another variable names.
///
/// Its `Debug` names the case, and the path of a file, and never writes a variable's text, which is the credential.
///
/// # Examples
///
/// ```
/// use kinegraph_exchange::Source;
///
/// let given = Source::Given("a-secret-credential".into());
/// assert!(!format!("{given:?}").contains("a-secret-credential"));
/// ```
#[derive(Clone)]
pub enum Source {
    /// A variable's text, as the system holds it.
    Given(OsString),
    /// A file, read whole.
    File(PathBuf),
}

impl fmt::Debug for Source {
    /// Writes the case's name, and the path of a file; never a variable's text.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Given(_) => formatter.write_str("Given"),
            Self::File(path) => formatter.debug_tuple("File").field(path).finish(),
        }
    }
}

/// Why what a variable or a file holds is no credential. It holds nothing of what was read.
///
/// `Empty`, `TooLong`, `WhiteSpace` and `ControlCharacter` are named as command line §5 names the causes of `credential_unusable`; the page gives `NotUtf8` and `Unreadable` one word, `unreadable`.
#[derive(Debug)]
pub enum Unusable {
    /// It holds nothing but white space.
    Empty,
    /// Its bytes are not UTF-8.
    NotUtf8,
    /// It is longer than its bound.
    TooLong,
    /// It holds white space inside.
    WhiteSpace,
    /// It holds a control character.
    ControlCharacter,
    /// The file cannot be read, as the system says.
    Unreadable(std::io::Error),
}

/// Returns the credential that `source` holds, of at most `longest` bytes, or why what it holds is none.
///
/// # Errors
///
/// Returns [`Unusable`] where what is read is no credential, or the file cannot be read.
///
/// # Examples
///
/// ```
/// use kinegraph_exchange::{Source, Unusable, credential};
///
/// let given = Source::Given(" a-credential\n".into());
/// assert_eq!(credential(&given, 64).ok().as_deref(), Some("a-credential"));
/// let spaced = Source::Given("a credential".into());
/// assert!(matches!(credential(&spaced, 64), Err(Unusable::WhiteSpace)));
/// ```
pub fn credential(source: &Source, longest: usize) -> Result<String, Unusable> {
    let bytes = match source {
        Source::Given(text) => text.as_encoded_bytes().to_vec(),
        Source::File(path) => fs::read(path).map_err(Unusable::Unreadable)?,
    };
    let lossy = String::from_utf8_lossy(&bytes);
    judged(
        match std::str::from_utf8(&bytes) {
            Ok(text) => Read::Whole(text),
            Err(_) => Read::Replaced(&lossy),
        },
        longest,
    )
}

/// The text that a credential is read from.
#[derive(Clone, Copy)]
enum Read<'a> {
    /// The text, where its bytes are UTF-8.
    Whole(&'a str),
    /// The text with each byte that is not UTF-8 replaced, where one is not.
    Replaced(&'a str),
}

/// Returns the credential that a text is, less the white space around it, or why it is none.
fn judged(read: Read<'_>, longest: usize) -> Result<String, Unusable> {
    let (Read::Whole(text) | Read::Replaced(text)) = read;
    let credential = text.trim_matches(spacious);
    if credential.is_empty() {
        return Err(Unusable::Empty);
    }
    if matches!(read, Read::Replaced(_)) {
        return Err(Unusable::NotUtf8);
    }
    if credential.len() > longest {
        return Err(Unusable::TooLong);
    }
    if credential.chars().any(spacious) {
        return Err(Unusable::WhiteSpace);
    }
    if credential.chars().any(char::is_control) {
        return Err(Unusable::ControlCharacter);
    }
    Ok(credential.to_owned())
}

/// Returns whether a character is white space, as Python's `str.isspace` takes it.
fn spacious(character: char) -> bool {
    character.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&character)
}
