// SPDX-License-Identifier: Apache-2.0
//! A principal, and how it is judged in a space (principals §4, steps 2 and 3).

use access::{Permission, Role, Space};

use crate::{Prefix, holds};

/// Who is asking: a person or a program, by its name and where it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Principal {
    /// Its name: `dev`; `listed:` and a listed credential's name; or an identity provider's prefix, a colon and the text of the claim that names the principal.
    name: String,
    /// Where it stands.
    standing: Standing,
}

/// Where a principal stands: what gives it its leave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// The development identity: every permission, in every space (principals §2.4).
    Development,
    /// A credential's, signed or listed: one role, in one space or in every space (§2.1, §2.3).
    Credential {
        /// The role that the credential gives.
        role: Role,
        /// The spaces that it is for.
        spaces: Spaces,
    },
}

/// The spaces that a credential is for: a credential for one space, or for every space.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spaces {
    /// One space.
    One(Space),
    /// Every space.
    Every,
}

/// Why a principal may not make a call: what the request is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denied {
    /// It has no role in the space, and is answered as though nothing were there.
    NotFound,
    /// Its role does not hold the permission. The role is said where the principal has one there: in the space, or in every space for a call that names none.
    Forbidden {
        /// The permission that the call needs.
        permission: Permission,
        /// The principal's role, where it has one to say.
        role: Option<Role>,
    },
}

impl Principal {
    /// The name of the development identity.
    pub const DEV: &'static str = "dev";

    /// What the name of each listed credential's principal begins with, before a colon.
    pub(crate) const LISTED: &'static str = "listed";

    /// Returns the development identity.
    #[must_use]
    pub fn development() -> Self {
        Self {
            name: Self::DEV.to_owned(),
            standing: Standing::Development,
        }
    }

    /// Returns the principal of the listed credential named `name`, which gives `role` in `spaces`.
    #[must_use]
    pub fn listed(name: &str, role: Role, spaces: Spaces) -> Self {
        Self {
            name: format!("{}:{name}", Self::LISTED),
            standing: Standing::Credential { role, spaces },
        }
    }

    /// Returns the principal of a signed credential of the identity provider whose prefix is `prefix`, whose naming claim is `name`, and which gives `role` in `spaces`.
    #[must_use]
    pub fn signed(prefix: &Prefix, name: &str, role: Role, spaces: Spaces) -> Self {
        Self {
            name: format!("{prefix}:{name}"),
            standing: Standing::Credential { role, spaces },
        }
    }

    /// Returns the principal's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns where the principal stands.
    #[must_use]
    pub const fn standing(&self) -> &Standing {
        &self.standing
    }

    /// Judges a call in `space` that needs `permission`: the principal has a role in the space, and the role holds the permission.
    ///
    /// # Errors
    ///
    /// [`Denied::NotFound`] where it has no role in the space, and [`Denied::Forbidden`], with its role, where the role does not hold the permission.
    pub fn in_space(&self, space: &Space, permission: Permission) -> Result<(), Denied> {
        match &self.standing {
            Standing::Development => Ok(()),
            Standing::Credential { role, spaces } => {
                let in_it = match spaces {
                    Spaces::One(own) => own == space,
                    Spaces::Every => true,
                };
                if !in_it {
                    Err(Denied::NotFound)
                } else if holds(*role, permission) {
                    Ok(())
                } else {
                    Err(Denied::Forbidden {
                        permission,
                        role: Some(*role),
                    })
                }
            }
        }
    }

    /// Judges a call that names no space and needs `permission`, as the server's metrics do (API §7.5): only a credential for every space whose role holds it may make it.
    ///
    /// # Errors
    ///
    /// [`Denied::Forbidden`], with the role where the credential is for every space.
    pub fn outside(&self, permission: Permission) -> Result<(), Denied> {
        match &self.standing {
            Standing::Development => Ok(()),
            Standing::Credential {
                role,
                spaces: Spaces::Every,
            } if holds(*role, permission) => Ok(()),
            Standing::Credential {
                role,
                spaces: Spaces::Every,
            } => Err(Denied::Forbidden {
                permission,
                role: Some(*role),
            }),
            Standing::Credential {
                role: _,
                spaces: Spaces::One(_),
            } => Err(Denied::Forbidden {
                permission,
                role: None,
            }),
        }
    }
}
