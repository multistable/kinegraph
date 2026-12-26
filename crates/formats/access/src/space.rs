// SPDX-License-Identifier: Apache-2.0
//! A space's name, in the one form that principals §1 admits.
//!
//! A [`Space`] is made by reading a text, and only a text of the form becomes one, so whatever holds a `Space` holds a name that the page admits. The schema says the same form, by a pattern and a length.

use std::str::FromStr;

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// The pattern that the schema states for a space's name, and for each name of its form, such as a secret's. [`is_named_as_a_space`] reads the same form.
pub(crate) const NAMED_AS_A_SPACE: &str = r"^[a-z0-9]+([-_][a-z0-9]+)*$";

/// The name of a space: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most (principals §1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub struct Space(#[schemars(pattern(NAMED_AS_A_SPACE), length(max = Space::LONGEST))] String);

impl Space {
    /// The most characters that a space's name holds.
    pub const LONGEST: usize = 63;

    /// How a space's name is written, as a sentence that a refusal or a description says (principals §1): the form that [`Space`] reads, and that the published schemas and the Python package say in the same words.
    pub const FORM: &str = "groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most";

    /// Returns the name, as it was read.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_access::Space;
    ///
    /// let space: Space = "team-a_2".parse()?;
    /// assert_eq!(space.as_str(), "team-a_2");
    /// assert!("Team".parse::<Space>().is_err());
    /// assert!("a--b".parse::<Space>().is_err());
    /// # Ok::<(), kinegraph_access::NotASpace>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for Space {
    type Err = NotASpace;

    /// Reads a space's name, and refuses a text that principals §1 does not admit.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if is_named_as_a_space(text) {
            Ok(Self(text.to_owned()))
        } else {
            Err(NotASpace)
        }
    }
}

/// Returns whether a text is written as principals §1 writes a space's name: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most. A secret's name is written so too (document §4).
pub(crate) fn is_named_as_a_space(text: &str) -> bool {
    if text.len() > Space::LONGEST {
        return false;
    }
    // A separator is refused at the start, after another, and at the end.
    let mut after_separator = true;
    for character in text.chars() {
        match character {
            'a'..='z' | '0'..='9' => after_separator = false,
            '-' | '_' if !after_separator => after_separator = true,
            _ => return false,
        }
    }
    !after_separator
}

impl<'de> Deserialize<'de> for Space {
    /// Reads a space's name as it is written, through [`Space::from_str`], so a text that it refuses is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|NotASpace| D::Error::custom("not a space's name"))
    }
}

/// A text that is not a space's name, as principals §1 writes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotASpace;
