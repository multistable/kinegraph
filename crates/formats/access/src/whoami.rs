// SPDX-License-Identifier: Apache-2.0
//! What a request that asks who its principal is answers: `whoami` (principals §3, API §7.4).
//!
//! The development identity is answered as a credential for every space, and the reply writes `dev` where a role goes, since it has every permission and no role does. So a role in this reply is one of five, [`WhoamiRole`], and nowhere else is `dev` a role.

use schemars::JsonSchema;
use serde::Serialize;

use crate::{Role, Space};

/// What `whoami` answers: the principal, and its role in each space that its credential is for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct Whoami {
    /// The principal's name.
    pub principal: String,
    /// Each space that the credential is for, with the role that it gives there. For a credential for every space, each space in which something was deployed, with that role.
    pub spaces: Vec<RoleInSpace>,
    /// The role that the credential gives in every space, where it is for every space.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub every_space: Option<WhoamiRole>,
}

/// A space, and the role that a credential gives in it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RoleInSpace {
    /// The space.
    pub space: Space,
    /// The role that the credential gives there.
    pub role: WhoamiRole,
}

/// A role, or the development identity, as `whoami` writes it where a role goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WhoamiRole {
    /// The role `viewer`.
    Viewer,
    /// The role `operator`.
    Operator,
    /// The role `admin`.
    Admin,
    /// The role `worker`.
    Worker,
    /// The development identity, which has every permission in every space.
    Dev,
}

impl From<Role> for WhoamiRole {
    fn from(role: Role) -> Self {
        match role {
            Role::Viewer => Self::Viewer,
            Role::Operator => Self::Operator,
            Role::Admin => Self::Admin,
            Role::Worker => Self::Worker,
        }
    }
}
