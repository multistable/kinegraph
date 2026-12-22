// SPDX-License-Identifier: Apache-2.0
//! A reason's class: which of six kinds a reason is, which says what its client may do (API §4).
//!
//! A problem writes the class as `code`. A client that meets a reason that it does not know acts on its class, so the six are fixed: a later version adds reasons, never a class. So a class is read from its name, and a name that is none of the six is refused.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Which of six kinds a reason is, written as a problem's `code`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    /// The client presents a credential, or a good one.
    Unauthenticated,
    /// The client named something that is not there for it.
    NotFound,
    /// The client sent a request that is not written as the server takes it, and mends the request.
    InvalidInput,
    /// The client was understood, and asked for what may not be done as things stand.
    Refused,
    /// The client may make the same request again.
    Transient,
    /// The client met a fault of the server's own.
    Generic,
}

impl Class {
    /// Every class, in the page's order.
    pub const ALL: [Self; 6] = [
        Self::Unauthenticated,
        Self::NotFound,
        Self::InvalidInput,
        Self::Refused,
        Self::Transient,
        Self::Generic,
    ];

    /// Returns the class's name, as a problem's `code` writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unauthenticated => "unauthenticated",
            Self::NotFound => "not_found",
            Self::InvalidInput => "invalid_input",
            Self::Refused => "refused",
            Self::Transient => "transient",
            Self::Generic => "generic",
        }
    }
}
