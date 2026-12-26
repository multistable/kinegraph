// SPDX-License-Identifier: Apache-2.0
//! What a line says beside its result or its refusal: the server and the space that the leaf asked, each with the place that gave it, and the next actions (command line §2, §6).
//!
//! A space is never given by a default (command line §6), so the place that names one is a [`Named`], which has no default; a server's may be, so its place is a [`Source`]. A space is the text that the leaf was told, of principals §1's form or not: the command line refuses only a space that is not given (`no_space`), and leaves a name of another form to the server, so a line holds what it was told, cut as a text that the caller gave is (command line §10 item 3), by the program that makes the line. That each is the set that its row of §2 gives is held by `each_place_is_the_one_that_section_2_gives`. The page does not call either set closed, so a later build of version 1 may write a place more (command line §3): each keeps a word that this build does not know as its case `Later`, which a reader reads past, as the line's reason does. That case holds a [`LaterPlace`], which only the reader makes, and only of a word that is none of the places that this build writes, so a writer's place stays one of the set, and a line reads back as the line that was written.

use std::borrow::Cow;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The server that a leaf asked, or tried to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ServerAsked {
    /// Its address, as the program parsed it.
    pub value: String,
    /// The place that gave it.
    pub source: Source,
}

/// The place of command line §6's table that gave a server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// `--server`.
    Option,
    /// `KINEGRAPH_SERVER`.
    Variable,
    /// Neither: the address where a server in development listens.
    Default,
    /// A place that this build does not know, which a later build wrote.
    Later(LaterPlace),
}

impl Source {
    /// Every place that this build knows, in the order of the page's row.
    pub const ALL: [Self; 3] = [Self::Option, Self::Variable, Self::Default];

    /// Returns the place's name, as the line writes it.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Option => "option",
            Self::Variable => "variable",
            Self::Default => "default",
            Self::Later(later) => &later.0,
        }
    }

    /// Returns the place that has the name, as the reader takes it: one that this build knows, or one that it does not.
    fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|known| known.name() == name)
            .unwrap_or_else(|| Self::Later(LaterPlace(name.to_owned())))
    }
}

/// The space that a leaf asked about, or tried to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SpaceAsked {
    /// Its name, as the leaf was told it.
    pub value: String,
    /// The place that named it.
    pub source: Named,
}

/// The place of command line §6's table that named a space: there is no default.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Named {
    /// `--space`.
    Option,
    /// `KINEGRAPH_SPACE`.
    Variable,
    /// A place that this build does not know, which a later build wrote.
    Later(LaterPlace),
}

impl Named {
    /// Every place that this build knows, in the order of the page's row.
    pub const ALL: [Self; 2] = [Self::Option, Self::Variable];

    /// Returns the place's name, as the line writes it.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Option => "option",
            Self::Variable => "variable",
            Self::Later(later) => &later.0,
        }
    }

    /// Returns the place that has the name, as the reader takes it: one that this build knows, or one that it does not.
    fn from_name(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|known| known.name() == name)
            .unwrap_or_else(|| Self::Later(LaterPlace(name.to_owned())))
    }
}

/// A place that this build does not know, which a later build of version 1 wrote: made by the reader alone, of a word that is none of the places that this build writes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LaterPlace(String);

impl LaterPlace {
    /// Returns the word that names the place.
    #[must_use]
    pub fn word(&self) -> &str {
        &self.0
    }
}

/// Writes a place as its name, and reads it from its name, keeping one that this build does not know.
macro_rules! by_name {
    ($place:ident, $description:literal) => {
        impl Serialize for $place {
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.name())
            }
        }

        impl<'de> Deserialize<'de> for $place {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                String::deserialize(deserializer).map(|name| Self::from_name(&name))
            }
        }

        impl JsonSchema for $place {
            fn schema_name() -> Cow<'static, str> {
                Cow::Borrowed(stringify!($place))
            }

            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                let words: Vec<&str> = Self::ALL.iter().map(Self::name).collect();
                json_schema!({"type": "string", "description": $description, "enum": words})
            }
        }
    };
}

by_name!(
    Source,
    "The place of command line §6's table that gave the server."
);
by_name!(
    Named,
    "The place of command line §6's table that named the space: there is no default."
);

/// An invocation that may follow, written so that it runs as it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NextAction {
    /// The invocation.
    pub command: String,
    /// What it does, in one sentence.
    pub description: String,
}
