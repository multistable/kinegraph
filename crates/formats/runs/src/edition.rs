// SPDX-License-Identifier: Apache-2.0
//! The edition of the engine's rules that a run keeps from its start, which its state names (machine §1, versions §2).
//!
//! An edition is written as a number, as the versions page writes it. This build carries one, edition `1`, so a state of another edition is refused when it is read: no rule here would answer for it as its own edition does.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// An edition of the engine's rules: the version that a run keeps (foundations §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    /// Edition `1`, which the machine's page states.
    One,
}

impl Edition {
    /// Returns the number that the edition is written as.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_runs::Edition;
    ///
    /// assert_eq!(Edition::One.number(), 1);
    /// ```
    #[must_use]
    pub const fn number(self) -> u64 {
        match self {
            Self::One => 1,
        }
    }
}

impl Serialize for Edition {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(self.number())
    }
}

impl<'de> Deserialize<'de> for Edition {
    /// Reads an edition from its number, and refuses a number of an edition that this build does not carry.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match u64::deserialize(deserializer)? {
            1 => Ok(Self::One),
            _ => Err(D::Error::custom(
                "an edition that this build does not carry",
            )),
        }
    }
}

impl JsonSchema for Edition {
    fn schema_name() -> Cow<'static, str> {
        "Edition".into()
    }

    /// States an edition as the number that it is written as: of the editions, those that this build carries, and the least of every edition, 1, from which versions §2 counts them.
    fn json_schema(_generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "The edition of the engine's rules that a run keeps (versions §2), written as its number.",
            "enum": [Self::One.number()],
            "minimum": 1,
        })
    }
}
