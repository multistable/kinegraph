// SPDX-License-Identifier: Apache-2.0
//! Who can clear a refusal: the caller, or whoever runs the server (API §4, command line §2).
//!
//! It is fixed for each reason, the API's and the program's alike, and stated beside the reason's class: a class says what the client may do, and this says who can make the refusal go. A reason answers `server` only where nothing on the caller's side clears it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Who can clear a refusal for a reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Answers {
    /// The one that gave the request or the invocation can clear it, by changing it or by giving it again later.
    Caller,
    /// Nothing that the caller changes will clear it: whoever runs the server must change a role, a setting, the store or a build.
    Server,
}

impl Answers {
    /// Returns its name, as a reason's item and the line's `error` write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Caller => "caller",
            Self::Server => "server",
        }
    }
}
