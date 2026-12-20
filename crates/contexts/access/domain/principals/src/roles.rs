// SPDX-License-Identifier: Apache-2.0
//! Which role holds which permission: the table of principals §3.

use access::{Permission, Role};

/// Returns whether `role` holds `permission`.
///
/// # Examples
///
/// ```
/// use access::{Permission, Role};
/// use kinegraph_principals::holds;
///
/// assert!(holds(Role::Operator, Permission::Stop));
/// assert!(!holds(Role::Worker, Permission::Read));
/// ```
#[must_use]
pub const fn holds(role: Role, permission: Permission) -> bool {
    match permission {
        // A viewer watches.
        Permission::Read | Permission::Plan => match role {
            Role::Viewer | Role::Operator | Role::Admin => true,
            Role::Worker => false,
        },
        // An operator also acts on runs.
        Permission::Start
        | Permission::Message
        | Permission::Stop
        | Permission::Answer
        | Permission::Label => match role {
            Role::Operator | Role::Admin => true,
            Role::Viewer | Role::Worker => false,
        },
        // An admin also changes what is live.
        Permission::Deploy | Permission::Delete => match role {
            Role::Admin => true,
            Role::Viewer | Role::Operator | Role::Worker => false,
        },
        // A worker does a space's work, and reads nothing.
        Permission::Work | Permission::HandIn => match role {
            Role::Worker => true,
            Role::Viewer | Role::Operator | Role::Admin => false,
        },
    }
}
