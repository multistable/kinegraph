// SPDX-License-Identifier: Apache-2.0
//! access's decisions against `docs/spec/principals.md`: the table of roles, a credential read into its principal, the origin rule, and a principal judged in a space.

mod credentials;
mod in_space;
mod origin;
mod roles;
#[path = "../../../../../../formats/access/tests/access/tables.rs"]
mod tables;
