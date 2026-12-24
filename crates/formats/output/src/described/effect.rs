// SPDX-License-Identifier: Apache-2.0
//! What a leaf does to what it works on, and what an option that makes it do more states as its own (command line §7).
//!
//! The three effects are a closed set, ordered from the least to the most. An option that makes a leaf do more states its effect as `x-effect` in its schema in the leaf's `parameters`, with the prefix that the published language's own keywords carry, so a leaf's options are stated in one place.

use schemars::JsonSchema;
use serde::Serialize;

/// What a leaf does to what it works on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// It changes nothing.
    Read,
    /// It changes what it works on.
    Write,
    /// It removes or ends something, and does nothing without `--yes`.
    Destructive,
}

impl Effect {
    /// Every effect, from the least to the most.
    pub const ALL: [Self; 3] = [Self::Read, Self::Write, Self::Destructive];

    /// The keyword under which an option's schema states an effect of its own.
    pub const KEYWORD: &'static str = "x-effect";

    /// Returns the effect's name, as `effect` and `x-effect` write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Destructive => "destructive",
        }
    }

    /// Returns the effect that has the name, or none.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|effect| effect.name() == name)
    }
}
