// SPDX-License-Identifier: Apache-2.0
//! Who is asking, and what they may do: access's decisions, as `docs/spec/principals.md` states them.
//!
//! A request's credential, read from the texts of its `Authorization` and `Origin` headers, becomes its [`Principal`] or a refusal ([`Gate::principal`], principals §2). A principal is then judged in the space that a request names, and for the permission that it needs ([`Principal::in_space`], §4), by the table of §3 ([`holds`]). Everything here takes texts and gives verdicts: no clock, no network, and no type of HTTP.

mod credential;
mod gate;
mod origin;
mod principal;
mod roles;

pub use credential::{LONGEST, Listed, ListedCredential, Repeated};
pub use gate::{Authorization, Gate, Mode, NoPrincipal};
pub use origin::OwnAddresses;
pub use principal::{Denied, Principal, Spaces, Standing};
pub use roles::holds;
