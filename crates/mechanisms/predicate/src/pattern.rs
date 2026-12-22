// SPDX-License-Identifier: Apache-2.0
//! A pattern: a regular expression as the `regex` crate reads one, built within its bound.

use regex::{Error, Regex, RegexBuilder};

use crate::refusal::{Bounds, Refusal};

/// A regular expression as the `regex` crate reads one, which has no look-around and no
/// back-reference. It is found or not in a text in a time that grows with the text times
/// the size of what the pattern builds to, which is bounded by its [`Bounds`]. Two
/// patterns are equal where their texts are.
#[derive(Debug, Clone)]
pub struct Pattern {
    /// The expression, built.
    regex: Regex,
}

impl Pattern {
    /// Builds the pattern that `text` writes, held to `bounds`.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::Long`] where `text` holds more code points than `bounds` allow,
    /// [`Refusal::Large`] where what it builds to is larger than they allow, and else
    /// [`Refusal::Unread`] where the `regex` crate reads no pattern in it.
    pub fn new(text: &str, bounds: Bounds) -> Result<Self, Refusal> {
        let characters = text.chars().count();
        if characters > bounds.characters {
            return Err(Refusal::Long { characters });
        }
        let regex = RegexBuilder::new(text)
            .size_limit(bounds.built)
            .build()
            .map_err(|error| {
                if matches!(error, Error::CompiledTooBig(_)) {
                    Refusal::Large
                } else {
                    Refusal::Unread {
                        message: error.to_string(),
                    }
                }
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
