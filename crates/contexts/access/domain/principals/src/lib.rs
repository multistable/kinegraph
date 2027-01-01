// SPDX-License-Identifier: Apache-2.0
//! Who is asking, and what they may do: access's decisions, as `docs/spec/principals.md` states them.
//!
//! A request's credential, read from the texts of its `Authorization` and `Origin` headers, becomes its [`Principal`] or a refusal ([`Gate::principal`], principals §2). A signed credential becomes one in two steps, since its identity provider's keys are to be fetched: the gate gives it as [`Unproved`], which says what is to be proved, and what the keys say of that, a [`Proof`], makes it a principal or a refusal ([`Unproved::principal`], §2.1). A principal is then judged in the space that a request names, and for the permission that it needs ([`Principal::in_space`], §4), by the table of §3 ([`holds`]). Everything here takes texts and gives verdicts: no clock, the instant of a proof being given with it, no network, and no type of HTTP.

mod credential;
mod gate;
mod identity_provider;
mod members;
mod origin;
mod principal;
mod roles;
mod signed;

pub use credential::{Listed, ListedCredential, Repeated};
pub use gate::{Authorization, Gate, Mode, NoPrincipal, Presented};
pub use identity_provider::{
    ClaimValue, Gives, IdentityProvider, IdentityProviders, NoPrefix, Prefix, Required, RoleGiven,
    Shared, SpaceGiven,
};
pub use origin::OwnAddresses;
pub use principal::{Denied, Principal, Spaces, Standing};
pub use roles::holds;
pub use signed::{Algorithm, Proof, Signed, Unproved};
