// SPDX-License-Identifier: Apache-2.0
//! A secret's name, which is written as a space's name is (document §4).
//!
//! A document reads a secret by its name, and a worker is handed the name with the position in a configuration that the value fills. A [`SecretName`] is made by reading a text, through the same reader as a space's name, so the two forms cannot drift apart.

use std::str::FromStr;

use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::Space;
use crate::space::{NAMED_AS_A_SPACE, is_named_as_a_space};

/// The name of a secret: groups of lower-case letters and digits, joined by single hyphens or underscores, 63 characters at most, as a space's name is (document §4, principals §1).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub struct SecretName(#[schemars(pattern(NAMED_AS_A_SPACE), length(max = Space::LONGEST))] String);

impl SecretName {
    /// Returns the name, as it was read.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_access::SecretName;
    ///
    /// let name: SecretName = "shop_key".parse()?;
    /// assert_eq!(name.as_str(), "shop_key");
    /// assert!("SHOP_KEY".parse::<SecretName>().is_err());
    /// # Ok::<(), kinegraph_access::NotASecretName>(())
    /// ```
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for SecretName {
    type Err = NotASecretName;

    /// Reads a secret's name, and refuses a text that is not written as a space's name is.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        if is_named_as_a_space(text) {
            Ok(Self(text.to_owned()))
        } else {
            Err(NotASecretName)
        }
    }
}

impl<'de> Deserialize<'de> for SecretName {
    /// Reads a secret's name as it is written, through [`SecretName::from_str`], so a text that it refuses is refused.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|NotASecretName| D::Error::custom("not a secret's name"))
    }
}

/// A text that is not a secret's name, as document §4 writes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotASecretName;
