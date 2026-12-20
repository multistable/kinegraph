// SPDX-License-Identifier: Apache-2.0
//! The published language of access: who is asking, in which space, and what they may do there.
//!
//! The types here are the names that `docs/spec/principals.md` gives, each in the form that its section states: a space's name (§1), the checks of a credential (§2.1, §2.3), the four roles and the eleven permissions (§3), and what a request that asks who its principal is answers (§3, and API §7.4). A schema is written from each, and a reply or a refusal of another context names them through these types alone. Which role holds which permission is access's to decide, and stands in its context, not here.

mod check;
mod role;
mod space;
mod whoami;

pub use check::Check;
pub use role::{NotARole, Permission, Role};
pub use space::{NotASpace, Space};
pub use whoami::{RoleInSpace, Whoami, WhoamiRole};
