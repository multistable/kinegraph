// SPDX-License-Identifier: Apache-2.0
//! The line as it is printed, and each event of a leaf that stays as it is: JSON in UTF-8 with no white space outside a text but one line feed at its end, each character escaped that could end a line or steer a terminal, and within its bound (command line §1, §10).
//!
//! The writer says that a line does not fit, and never cuts it: what to cut, and how to say so, is the leaf's (command line §10), so it is the program that makes a line which fits. That each character of §10 is escaped, and that the bounds are the page's, is held by `each_character_of_section_10_is_escaped` and `the_bounds_are_the_pages`.

use std::fmt::Write as _;

use serde::Serialize;

use crate::Line;

/// Why a line is not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unwritten {
    /// A value in it cannot be written as JSON.
    NotJson,
    /// It nests deeper than anything that is read may (bounds §1).
    TooDeep,
    /// It is longer than its bound.
    PastBound {
        /// How many bytes it would be, its line feed among them.
        bytes: usize,
        /// Its bound: a refusal's or a result's.
        bound: usize,
    },
}

impl std::fmt::Display for Unwritten {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotJson => formatter.write_str("a value of the line cannot be written as JSON"),
            Self::TooDeep => write!(formatter, "the line nests deeper than {}", nesting::DEEPEST),
            Self::PastBound { bytes, bound } => {
                write!(
                    formatter,
                    "the line is {bytes} bytes, past its bound of {bound}"
                )
            }
        }
    }
}

impl std::error::Error for Unwritten {}

impl Line {
    /// The most bytes that a refusal's line holds, its line feed among them.
    pub const REFUSAL_BYTES: usize = 4_096;

    /// The most bytes that a result's line holds, its line feed among them.
    pub const RESULT_BYTES: usize = 8_192;

    /// Returns the line as the program prints it, ended by its one line feed.
    ///
    /// # Errors
    ///
    /// [`Unwritten`] where a value cannot be written as JSON, where the line nests deeper than anything that is read may, or where it is longer than its bound.
    pub fn text(&self) -> Result<String, Unwritten> {
        printed(self, self.bound())
    }
}

/// Returns how many bytes `value` takes where a line holds it: its JSON, with each character that a line escapes written as its escape. A program that fits a list of a line to its bound adds what each item takes (command line §10).
///
/// # Errors
///
/// [`Unwritten::NotJson`] where `value` cannot be written as JSON.
///
/// # Examples
///
/// ```
/// use kinegraph_output::written_bytes;
///
/// assert_eq!(written_bytes(&"a"), Ok(3));
/// assert_eq!(written_bytes(&"\u{2028}"), Ok(8));
/// ```
pub fn written_bytes(value: &impl Serialize) -> Result<usize, Unwritten> {
    Ok(written_json(value)?.len())
}

/// Returns `value` as JSON with each character that a line escapes written as its escape, as a line writes its texts, with no line feed and no bound: the writing that another line of the program's, such as a line of its log (security §4), shares with the line (command line §10).
///
/// # Errors
///
/// [`Unwritten::NotJson`] where `value` cannot be written as JSON.
///
/// # Examples
///
/// ```
/// use kinegraph_output::written_json;
///
/// assert_eq!(written_json(&"a\u{2028}\n").as_deref(), Ok(r#""a\u2028\n""#));
/// ```
pub fn written_json(value: &impl Serialize) -> Result<String, Unwritten> {
    let json = serde_json::to_string(value).map_err(|_| Unwritten::NotJson)?;
    Ok(escaped(&json))
}

/// Returns `value` as the program prints a line or an event: JSON with each character that [`is_escaped`] names written as its escape, ended by one line feed, no deeper than anything that is read and no longer than `bound`.
pub(crate) fn printed(value: &impl Serialize, bound: usize) -> Result<String, Unwritten> {
    let json = serde_json::to_string(value).map_err(|_| Unwritten::NotJson)?;
    let mut text = escaped(&json);
    text.push('\n');
    if nesting::past(text.as_bytes(), nesting::DEEPEST).is_some() {
        return Err(Unwritten::TooDeep);
    }
    if text.len() > bound {
        return Err(Unwritten::PastBound {
            bytes: text.len(),
            bound,
        });
    }
    Ok(text)
}

/// Returns whether a character could end a line for some reader or steer a terminal, and is written as its escape though JSON does not ask it: U+007F to U+009F, U+2028, U+2029, and the bidirectional controls U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to U+2069 (command line §10).
const fn is_escaped(character: char) -> bool {
    matches!(
        character,
        '\u{7f}'..='\u{9f}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{61c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}'
    )
}

/// Returns JSON text with each character that [`is_escaped`] names written as `\u` and four lower-case hexadecimal digits. JSON holds such a character inside a text alone, a key's or a value's, so writing it so changes no value.
fn escaped(json: &str) -> String {
    let mut text = String::with_capacity(json.len());
    for character in json.chars() {
        if is_escaped(character) {
            let _ = write!(text, "\\u{:04x}", u32::from(character));
        } else {
            text.push(character);
        }
    }
    text
}
