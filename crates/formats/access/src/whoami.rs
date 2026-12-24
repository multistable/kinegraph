// SPDX-License-Identifier: Apache-2.0
//! What a request that asks who its principal is answers: `whoami` (principals §3, API §7.4).
//!
//! A credential for some spaces is answered with its role in each. A credential for every space is answered with its role, and with each space in which something was deployed. The development identity is answered as a credential for every space is, and writes `dev` where a role goes, since it has every permission and no role does. `dev` stands where a role goes in its reply alone.
//!
//! The three cases write the same members: `principal`, `spaces` and, for every space, `every_space`. The schema states each case's own.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, Serializer};

use crate::{Role, Space};

/// What `whoami` answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whoami {
    /// A credential for some spaces.
    Spaces {
        /// The principal's name.
        principal: String,
        /// Each space that the credential is for, once, with the role that it gives there.
        roles: BTreeMap<Space, Role>,
    },
    /// A credential for every space.
    EverySpace {
        /// The principal's name.
        principal: String,
        /// The role that the credential gives in every space.
        role: Role,
        /// Each space in which something was deployed.
        deployed: BTreeSet<Space>,
    },
    /// The development identity.
    Development {
        /// Each space in which something was deployed.
        deployed: BTreeSet<Space>,
    },
}

/// What `whoami` answers: the principal, and its role in each space that its credential is for. Its cases are told apart by the principal, the development identity's or another, and by whether `every_space` is there.
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "Whoami")]
enum Written<'a> {
    /// A credential for some spaces: its role in each, and no `every_space`.
    #[schemars(extend("not" = {"required": ["every_space"]}))]
    Spaces {
        /// The principal's name, which is not the development identity's.
        #[schemars(extend("not" = {"$ref": "#/$defs/Dev"}))]
        principal: &'a str,
        /// Each space that the credential is for, with the role that it gives there.
        spaces: Vec<RoleInSpace<'a>>,
    },
    /// A credential for every space: each space in which something was deployed, with the role that the credential gives in every space.
    EverySpace {
        /// The principal's name, which is not the development identity's.
        #[schemars(extend("not" = {"$ref": "#/$defs/Dev"}))]
        principal: &'a str,
        /// Each space in which something was deployed, with that role.
        spaces: Vec<RoleInSpace<'a>>,
        /// The role that the credential gives in every space.
        every_space: Role,
    },
    /// The development identity: each space in which something was deployed, with `dev` where a role goes.
    Development {
        /// The development identity's name.
        principal: Dev,
        /// Each space in which something was deployed, with `dev`.
        spaces: Vec<DevInSpace<'a>>,
        /// `dev`, in every space.
        every_space: Dev,
    },
}

/// A space, and the role that a credential gives in it.
#[derive(Serialize, JsonSchema)]
struct RoleInSpace<'a> {
    /// The space.
    space: &'a Space,
    /// The role that the credential gives there.
    role: Role,
}

/// A space, and `dev` where a role goes.
#[derive(Serialize, JsonSchema)]
struct DevInSpace<'a> {
    /// The space.
    space: &'a Space,
    /// `dev`.
    role: Dev,
}

/// What a principal holds in a space, as `whoami` writes it where a role goes: a role, or `dev` of the development identity.
///
/// # Examples
///
/// ```
/// use kinegraph_access::{Role, RoleOrDev};
///
/// assert_eq!(serde_json::to_value(RoleOrDev::Role(Role::Viewer))?, "viewer");
/// assert_eq!(serde_json::to_value(RoleOrDev::Dev)?, "dev");
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoleOrDev {
    /// A role that a credential gives.
    Role(Role),
    /// The development identity, which has every permission and no role.
    Dev,
}

/// What a principal holds in a space, as `whoami` writes it where a role goes.
#[derive(Serialize, JsonSchema)]
#[serde(untagged)]
#[schemars(rename = "RoleOrDev")]
enum RoleOrDevWritten {
    /// A role that a credential gives.
    Role(Role),
    /// `dev`, of the development identity.
    Dev(Dev),
}

impl From<RoleOrDev> for RoleOrDevWritten {
    fn from(role_or_dev: RoleOrDev) -> Self {
        match role_or_dev {
            RoleOrDev::Role(role) => Self::Role(role),
            RoleOrDev::Dev => Self::Dev(Dev::Dev),
        }
    }
}

impl Serialize for RoleOrDev {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        RoleOrDevWritten::from(*self).serialize(serializer)
    }
}

impl JsonSchema for RoleOrDev {
    fn schema_name() -> Cow<'static, str> {
        RoleOrDevWritten::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        RoleOrDevWritten::json_schema(generator)
    }
}

/// The development identity, which has every permission in every space, written `dev`. Its schema states it as one constant and not as a set of one word: it is the one name of a principal, written where a role is written, which is no role (principals §2.4, API §7), and no page says of it that a later build may add a word, as versions §2 says of a set.
#[derive(Serialize)]
enum Dev {
    /// `dev`.
    #[serde(rename = "dev")]
    Dev,
}

impl JsonSchema for Dev {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Dev")
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({
            "type": "string",
            "const": "dev",
            "description": "The development identity, which has every permission in every space, written `dev`.",
        })
    }
}

impl Serialize for Whoami {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let written = match self {
            Self::Spaces { principal, roles } => Written::Spaces {
                principal,
                spaces: (roles.iter())
                    .map(|(space, &role)| RoleInSpace { space, role })
                    .collect(),
            },
            Self::EverySpace {
                principal,
                role,
                deployed,
            } => Written::EverySpace {
                principal,
                spaces: (deployed.iter())
                    .map(|space| RoleInSpace { space, role: *role })
                    .collect(),
                every_space: *role,
            },
            Self::Development { deployed } => Written::Development {
                principal: Dev::Dev,
                spaces: (deployed.iter())
                    .map(|space| DevInSpace {
                        space,
                        role: Dev::Dev,
                    })
                    .collect(),
                every_space: Dev::Dev,
            },
        };
        written.serialize(serializer)
    }
}

impl JsonSchema for Whoami {
    fn schema_name() -> Cow<'static, str> {
        Written::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        Written::json_schema(generator)
    }
}
