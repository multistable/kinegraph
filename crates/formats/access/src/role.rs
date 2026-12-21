// SPDX-License-Identifier: Apache-2.0
//! The four roles and the eleven permissions of principals §3, by their names.
//!
//! The table of which role holds which permission is a decision, and access's context makes it. These are the names alone, which a refusal, a setting and a reply write.

use std::str::FromStr;

use schemars::JsonSchema;
use serde::Serialize;

/// A named set of permissions. A credential gives at most one in a space (principals §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Watches: reads what the space keeps, and asks what a deployment would change.
    Viewer,
    /// Also acts on runs: starts, messages, stops, answers and labels them.
    Operator,
    /// Also changes what is live, and deletes the records of runs that have ended.
    Admin,
    /// Does a space's work: takes jobs and hands in a provider's events, and reads nothing.
    Worker,
}

impl Role {
    /// Every role, in the order of the page's table.
    pub const ALL: [Self; 4] = [Self::Viewer, Self::Operator, Self::Admin, Self::Worker];

    /// Returns the role's name, as the page and the settings write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Operator => "operator",
            Self::Admin => "admin",
            Self::Worker => "worker",
        }
    }
}

impl FromStr for Role {
    type Err = NotARole;

    /// Reads a role by its name, and refuses a text that names none of the four.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|role| role.name() == text)
            .ok_or(NotARole)
    }
}

/// A text that names none of the four roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotARole;

/// Leave to do one act (principals §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// Read what the space keeps.
    Read,
    /// Ask what a deployment would change.
    Plan,
    /// Start a run by a workflow's name.
    Start,
    /// Send a message to a run.
    Message,
    /// Ask a run to stop.
    Stop,
    /// Answer an approval or a held firing.
    Answer,
    /// Put a label on a run.
    Label,
    /// Make a deployment.
    Deploy,
    /// Delete the record of a run that has ended.
    Delete,
    /// Take jobs, beat and settle.
    Work,
    /// Hand in a provider's events.
    HandIn,
}

impl Permission {
    /// Every permission, in the order of the page's table.
    pub const ALL: [Self; 11] = [
        Self::Read,
        Self::Plan,
        Self::Start,
        Self::Message,
        Self::Stop,
        Self::Answer,
        Self::Label,
        Self::Deploy,
        Self::Delete,
        Self::Work,
        Self::HandIn,
    ];

    /// Returns the permission's name, as the page and a refusal write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Plan => "plan",
            Self::Start => "start",
            Self::Message => "message",
            Self::Stop => "stop",
            Self::Answer => "answer",
            Self::Label => "label",
            Self::Deploy => "deploy",
            Self::Delete => "delete",
            Self::Work => "work",
            Self::HandIn => "hand_in",
        }
    }
}
