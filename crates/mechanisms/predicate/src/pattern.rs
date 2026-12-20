// SPDX-License-Identifier: Apache-2.0
//! A pattern: a regular expression as the `regex` crate reads one, built within its bound.

use regex::Regex;

use crate::refusal::{MOST_CHARACTERS, Refusal};

/// A regular expression as the `regex` crate reads one, which has no look-around and no
/// back-reference, and is found or not in a text in a time that grows with the text alone.
#[derive(Debug, Clone)]
pub struct Pattern {
    /// The expression, built.
    regex: Regex,
}

impl Pattern {
    /// Builds the pattern that `text` writes.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::Long`] where `text` holds more than [`MOST_CHARACTERS`] code
    /// points, and else [`Refusal::Unread`] where the `regex` crate reads no pattern in it,
    /// or reads one larger than it builds.
    pub fn new(text: &str) -> Result<Self, Refusal> {
        let characters = text.chars().count();
        if characters > MOST_CHARACTERS {
            return Err(Refusal::Long { characters });
        }
        let regex = Regex::new(text).map_err(|error| Refusal::Unread {
            message: error.to_string(),
        })?;
        Ok(Self { regex })
    }

    /// Returns the text that the pattern was built from.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.regex.as_str()
    }

    /// Returns whether the pattern is found anywhere in `text`.
    pub(crate) fn is_found_in(&self, text: &str) -> bool {
        self.regex.is_match(text)
    }
}

impl PartialEq for Pattern {
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for Pattern {}
