// SPDX-License-Identifier: Apache-2.0
//! What a request that asks who its principal is answers: `whoami` (principals §3, API §7.4).
//!
//! A credential for some spaces is answered with its role in each. A credential for every space is answered with its role, and with each space in which something was deployed; the development identity is answered so, and the reply writes `dev` where a role goes, since it has every permission and no role does. So a role in this reply is a [`WhoamiRole`]: one of the four, or `dev`, and nowhere else is `dev` written where a role goes.
//!
//! Both cases write the same three members, `principal`, `spaces` and, for a credential for every space alone, `every_space`. The schema states those members, and not which case writes which.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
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
    /// A credential for every space, or the development identity.
    EverySpace {
        /// The principal's name.
        principal: String,
        /// The role that the credential gives in every space, or `dev`.
        role: WhoamiRole,
        /// Each space in which something was deployed.
        deployed: BTreeSet<Space>,
    },
}

/// A role, or the development identity, as `whoami` writes it where a role goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WhoamiRole {
    /// A role, written by its own name.
    Role(Role),
    /// The development identity, written `dev`.
    Dev,
}

impl WhoamiRole {
    /// How the development identity is written where a role goes.
    pub const DEV: &'static str = "dev";
}

impl From<Role> for WhoamiRole {
    fn from(role: Role) -> Self {
        Self::Role(role)
    }
}

impl Serialize for WhoamiRole {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Role(role) => role.serialize(serializer),
            Self::Dev => serializer.serialize_str(Self::DEV),
        }
    }
}

impl JsonSchema for WhoamiRole {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("WhoamiRole")
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let role = generator.subschema_for::<Role>();
        json_schema!({
            "description": "A role, or the development identity, as `whoami` writes it where a role goes.",
            "anyOf": [
                role,
                {
                    "type": "string",
                    "const": Self::DEV,
                    "description": "The development identity, which has every permission in every space.",
                },
            ],
        })
    }
}

/// What `whoami` answers: the principal, and its role in each space that its credential is for.
///
/// It is how both cases of [`Whoami`] are written.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "Whoami")]
struct Written<'a> {
    /// The principal's name.
    principal: &'a str,
    /// Each space that the credential is for, with the role that it gives there. For a credential for every space, each space in which something was deployed, with that role.
    spaces: Vec<RoleInSpace<'a>>,
    /// The role that the credential gives in every space, where it is for every space.
    #[serde(skip_serializing_if = "Option::is_none")]
    every_space: Option<WhoamiRole>,
}

/// A space, and the role that a credential gives in it.
#[derive(Serialize, JsonSchema)]
struct RoleInSpace<'a> {
    /// The space.
    space: &'a Space,
    /// The role that the credential gives there.
    role: WhoamiRole,
}

impl Serialize for Whoami {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let written = match self {
            Self::Spaces { principal, roles } => Written {
                principal,
                spaces: (roles.iter())
                    .map(|(space, &role)| RoleInSpace {
                        space,
                        role: WhoamiRole::Role(role),
                    })
                    .collect(),
                every_space: None,
            },
            Self::EverySpace {
                principal,
                role,
                deployed,
            } => Written {
                principal,
                spaces: (deployed.iter())
                    .map(|space| RoleInSpace { space, role: *role })
                    .collect(),
                every_space: Some(*role),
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
