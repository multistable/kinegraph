// SPDX-License-Identifier: Apache-2.0
//! access's decisions against `docs/spec/principals.md`: the table of roles, a listed and a signed credential read into its principal, the identity providers that stand together, the origin rule, and a principal judged in a space.

extern crate access as kinegraph_access;

#[path = "../../../../../../formats/access/tests/access/by_name.rs"]
#[expect(dead_code, reason = "these tests build no set of spaces")]
mod by_name;
#[cfg(test)]
mod claims;
mod credentials;
#[cfg(test)]
mod identity_providers;
mod in_space;
#[cfg(test)]
mod jws;
mod origin;
mod roles;
#[cfg(test)]
mod signed;
#[path = "../../../../../../formats/access/tests/access/tables.rs"]
mod tables;
#[cfg(test)]
mod trusted;
