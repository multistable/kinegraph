// SPDX-License-Identifier: Apache-2.0
//! A connection's name: the name of an account at an outside system (providers §3).
//!
//! A node names the connection that it acts under, and a worker is handed that name. A [`ConnectionName`] is made by reading a text, and only a text of 1 to 128 characters becomes one, counted as the schema counts them: as code points. Any text of that length is a name, and it is compared exactly as it is written. Read from JSON, as a worker reads the job that names it, it is made by the same reader.

use std::str::FromStr;

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

/// The name of a connection: a text of 1 to 128 characters (providers §3).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub struct ConnectionName(#[schemars(length(min = 1, max = ConnectionName::LONGEST))] String);

impl ConnectionName {
    /// The most characters that a connection's name holds.
    pub const LONGEST: usize = 128;

    /// Returns the name, as it was read.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_access::ConnectionName;
    ///
    /// let name: ConnectionName = "Shop EU".parse()?;
    /// assert_eq!(name.as_str(), "Shop EU");
    /// assert!("".parse::<ConnectionName>().is_err());
    /// # Ok::<(), kinegraph_access::NotAConnectionName>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for ConnectionName {
    type Err = NotAConnectionName;

    /// Reads a connection's name, and refuses a text that is empty or longer than 128 characters.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if (1..=Self::LONGEST).contains(&text.chars().count()) {
            Ok(Self(text.to_owned()))
        } else {
            Err(NotAConnectionName)
        }
    }
}

impl<'de> Deserialize<'de> for ConnectionName {
    /// Reads a connection's name as it is written, through [`ConnectionName::from_str`], so a text that it refuses is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|NotAConnectionName| D::Error::custom("not a connection's name"))
    }
}

/// A text that is not a connection's name, as providers §3 writes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAConnectionName;
