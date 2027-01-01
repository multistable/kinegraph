// SPDX-License-Identifier: Apache-2.0
//! The identity providers that a server trusts, as its settings name them (principals §2.1, settings §3): what each credential of theirs must say, and what it gives.
//!
//! Where an identity provider's keys are is no part of this: it is told to what reads them alone, and a credential never says it.

use std::fmt;
use std::str::FromStr;

use access::Role;
use number::whole_number;
use serde_json::{Number, Value};

use crate::{Principal, Spaces};

/// What the name of each principal of an identity provider begins with: a lower-case letter, and then lower-case letters, digits and `-`, [`Prefix::LONGEST`] characters at most, and neither `listed` nor `dev`, which name principals that no identity provider names (principals §2.1, §6.4).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Prefix(String);

/// Why a text is no prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPrefix {
    /// It is not written as a prefix is.
    Form,
    /// It is `listed` or `dev`.
    Taken,
}

impl Prefix {
    /// The most characters of a prefix.
    pub const LONGEST: usize = 32;

    /// Returns the prefix's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Prefix {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FromStr for Prefix {
    type Err = NoPrefix;

    /// Returns the prefix that `text` writes.
    ///
    /// # Errors
    ///
    /// [`NoPrefix`] where it writes none.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_principals::{NoPrefix, Prefix};
    ///
    /// assert_eq!("staff-2".parse::<Prefix>().unwrap().as_str(), "staff-2");
    /// assert_eq!("2-staff".parse::<Prefix>(), Err(NoPrefix::Form));
    /// assert_eq!("listed".parse::<Prefix>(), Err(NoPrefix::Taken));
    /// ```
    fn from_str(text: &str) -> Result<Self, NoPrefix> {
        let written = text.starts_with(|first: char| first.is_ascii_lowercase())
            && text.len() <= Self::LONGEST
            && (text.bytes())
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        if !written {
            Err(NoPrefix::Form)
        } else if [Principal::LISTED, Principal::DEV].contains(&text) {
            Err(NoPrefix::Taken)
        } else {
            Ok(Self(text.to_owned()))
        }
    }
}

/// A value that the settings give for a claim, and that the claim is compared with (settings §3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClaimValue {
    /// A text.
    Text(String),
    /// A number.
    Number(Number),
    /// `true` or `false`.
    Boolean(bool),
}

impl ClaimValue {
    /// Returns whether `claim` is this value: of the same type, and for a number the same number however each is written, a whole one compared exactly (types §2.6).
    pub(crate) fn is(&self, claim: &Value) -> bool {
        match (self, claim) {
            (Self::Text(text), Value::String(claim)) => text == claim,
            (Self::Number(number), Value::Number(claim)) => {
                match (whole_number(number), whole_number(claim)) {
                    (Some(number), Some(claim)) => number == claim,
                    (None, None) => number.as_f64() == claim.as_f64(),
                    (Some(_), None) | (None, Some(_)) => false,
                }
            }
            (Self::Boolean(boolean), Value::Bool(claim)) => boolean == claim,
            (
                Self::Text(_) | Self::Number(_) | Self::Boolean(_),
                Value::Null
                | Value::Bool(_)
                | Value::Number(_)
                | Value::String(_)
                | Value::Array(_)
                | Value::Object(_),
            ) => false,
        }
    }
}

/// A claim that a credential must have, with exactly this value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Required {
    /// The claim's name.
    pub claim: String,
    /// Its value.
    pub value: ClaimValue,
}

/// The space that an identity provider's credentials are for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpaceGiven {
    /// The same for each: one space, or every space.
    Same(Spaces),
    /// The one that the claim of this name holds.
    Claim(String),
}

/// The role that an identity provider's credentials give.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoleGiven {
    /// The same for each.
    Same(Role),
    /// The one that the values of a claim give.
    Claim {
        /// The claim's name.
        claim: String,
        /// What each value gives, in the settings' order.
        gives: Vec<Gives>,
    },
}

/// A value of a claim, and the role that it gives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gives {
    /// The value.
    pub value: ClaimValue,
    /// The role.
    pub role: Role,
}

impl Gives {
    /// Returns the role of the first of `gives`, in their order, whose value is among `values`, or none where no value gives one.
    pub(crate) fn first(gives: &[Self], values: &[Value]) -> Option<Role> {
        (gives.iter())
            .find(|gives| values.iter().any(|value| gives.value.is(value)))
            .map(|gives| gives.role)
    }
}

/// An identity provider that a server trusts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdentityProvider {
    /// The text that a credential's `iss` must equal.
    pub issuer: String,
    /// The text that a credential's `aud` must hold.
    pub audience: String,
    /// What the name of each of its principals begins with.
    pub prefix: Prefix,
    /// The claim that names the principal.
    pub name: String,
    /// The claims that must be there, each with its value.
    pub required: Vec<Required>,
    /// The space that its credentials are for.
    pub space: SpaceGiven,
    /// The role that its credentials give.
    pub role: RoleGiven,
}

impl IdentityProvider {
    /// The claim that names the principal where the settings name none (principals §2.1).
    pub const NAME: &'static str = "sub";
}

/// The identity providers that a server trusts, in the order that its settings name them. The default trusts none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdentityProviders(Vec<IdentityProvider>);

/// Two identity providers that may not stand together (principals §6.4), by their ordinals in the settings' list, counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shared {
    /// They have one issuer, so one credential would be both's.
    Issuer {
        /// The ordinal of the first with that issuer.
        first: usize,
        /// The ordinal of a later one with it.
        again: usize,
    },
    /// They have one prefix, so a principal of each could have one name.
    Prefix {
        /// The ordinal of the first with that prefix.
        first: usize,
        /// The ordinal of a later one with it.
        again: usize,
    },
}

impl IdentityProviders {
    /// The most that a server's settings may name (principals §2.1), which whoever reads the settings holds them to.
    pub const MOST: usize = 8;

    /// Returns `providers` as those that a server trusts, in their order.
    ///
    /// # Errors
    ///
    /// Each [`Shared`], in the list's order, where one has the issuer or the prefix of an earlier one: none is then trusted, since neither may win.
    pub fn new(providers: impl IntoIterator<Item = IdentityProvider>) -> Result<Self, Vec<Shared>> {
        let providers: Vec<IdentityProvider> = providers.into_iter().collect();
        let mut shared = Vec::new();
        for (again, provider) in providers.iter().enumerate() {
            let before = || providers.iter().take(again);
            if let Some(first) = before().position(|other| other.issuer == provider.issuer) {
                shared.push(Shared::Issuer { first, again });
            }
            if let Some(first) = before().position(|other| other.prefix == provider.prefix) {
                shared.push(Shared::Prefix { first, again });
            }
        }
        if shared.is_empty() {
            Ok(Self(providers))
        } else {
            Err(shared)
        }
    }

    /// Returns the identity providers, in the order that the settings name them.
    #[must_use]
    pub fn in_order(&self) -> &[IdentityProvider] {
        &self.0
    }

    /// Returns the identity provider whose issuer is `issuer`, or none where the settings name none.
    pub(crate) fn of(&self, issuer: &str) -> Option<&IdentityProvider> {
        self.0.iter().find(|provider| provider.issuer == issuer)
    }
}
