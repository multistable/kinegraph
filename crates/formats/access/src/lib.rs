// SPDX-License-Identifier: Apache-2.0
//! The published language of access: who is asking, in which space, and what they may do there.
//!
//! The types here are the names that `docs/spec/principals.md` gives, each in the form that its section states: a space's name (§1), a credential's longest (§2) and its checks (§2.1, §2.3), the four roles and the eleven permissions (§3), what a request that asks who its principal is answers (§3, and API §7.4), and what that answer gives a principal in a space, which `doctor` writes (command line §8). Beside them stand the names of what a principal holds outside kinegraph: a secret's name, written as a space's name is (document §4), and a connection's name (providers §3); and the bound of a call's body (API §1), which a server reads and a client sends within. A schema is written from each, and a reply or a refusal of another context names them through these types alone. A space's name, a secret's and a connection's are read back through the same reader that makes them, so a text that it refuses is refused when read. Which role holds which permission is access's to decide, and stands in its context, not here.

mod body;
mod check;
mod connection;
mod role;
mod secret;
mod space;
mod whoami;

pub use body::LONGEST_BODY;
pub use check::{Check, LONGEST_CREDENTIAL};
pub use connection::{ConnectionName, NotAConnectionName};
pub use role::{NotARole, Permission, Role};
pub use secret::{NotASecretName, SecretName};
pub use space::{NotASpace, Space};
pub use whoami::{RoleOrDev, Whoami};
