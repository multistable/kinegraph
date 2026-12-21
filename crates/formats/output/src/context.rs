// SPDX-License-Identifier: Apache-2.0
//! The contexts, as the program names them.
//!
//! `crates/map.toml` lists the same contexts, in the same order and with the same sentences. A test holds the two together, so that the program never names a part that the map lacks.

use schemars::JsonSchema;
use serde::Serialize;

/// A part of the program with its own words and its own code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Context {
    /// What arrives from outside, and what it starts.
    Intake,
    /// What would happen.
    Rehearsals,
    /// What happens when a graph runs.
    Runs,
    /// What is live, and how it got there.
    Releases,
    /// What a workflow's document says, and whether it is right.
    Graphs,
    /// Who is asking, in which space, and may they.
    Access,
}

impl Context {
    /// Every context, in the map's order: from the top down.
    pub const ALL: [Self; 6] = [
        Self::Intake,
        Self::Rehearsals,
        Self::Runs,
        Self::Releases,
        Self::Graphs,
        Self::Access,
    ];

    /// Returns the context's name, as the program, the map and an address write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Intake => "intake",
            Self::Rehearsals => "rehearsals",
            Self::Runs => "runs",
            Self::Releases => "releases",
            Self::Graphs => "graphs",
            Self::Access => "access",
        }
    }
}
