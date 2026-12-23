// SPDX-License-Identifier: Apache-2.0
//! What a line says beside its outcome: the server and the space that the leaf asked, each with the place that gave it, and the next actions (command line §2, §6).
//!
//! A space is never given by a default (command line §6), so the place that names one is a [`Named`], which has no default; a server's may be, so its place is a [`Source`]. That each is the set that its row of §2 gives is held by `each_place_is_the_one_that_section_2_gives`.

use access::Space;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The server that a leaf asked, or tried to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ServerAsked {
    /// Its address, as the program parsed it.
    pub value: String,
    /// The place that gave it.
    pub source: Source,
}

/// The place of command line §6's table that gave a server.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// `--server`.
    Option,
    /// `KINEGRAPH_SERVER`.
    Variable,
    /// Neither: the address where a server in development listens.
    Default,
}

impl Source {
    /// Every place, in the order of the page's row.
    pub const ALL: [Self; 3] = [Self::Option, Self::Variable, Self::Default];

    /// Returns the place's name, as the line writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Option => "option",
            Self::Variable => "variable",
            Self::Default => "default",
        }
    }
}

/// The space that a leaf asked about, or tried to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SpaceAsked {
    /// Its name.
    pub value: Space,
    /// The place that named it.
    pub source: Named,
}

/// The place of command line §6's table that named a space: there is no default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Named {
    /// `--space`.
    Option,
    /// `KINEGRAPH_SPACE`.
    Variable,
}

impl Named {
    /// Every place, in the order of the page's row.
    pub const ALL: [Self; 2] = [Self::Option, Self::Variable];

    /// Returns the place's name, as the line writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Option => "option",
            Self::Variable => "variable",
        }
    }
}

/// An invocation that may follow, written so that it runs as it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NextAction {
    /// The invocation.
    pub command: String,
    /// What it does, in one sentence.
    pub description: String,
}
