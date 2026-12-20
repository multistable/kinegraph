// SPDX-License-Identifier: Apache-2.0
//! The first step of a request's judgment: its credential, with the origin rule (API §3, step 1; principals §2).

use access::Check;

use crate::credential::{is_listed_form, presented, signed};
use crate::{Listed, OwnAddresses, Principal};

/// The mode that a server runs in, as access reads it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mode {
    /// A request with no credential is given the development identity, unless a page of another origin makes it.
    Development(OwnAddresses),
    /// A request with no credential is refused.
    Production,
}

/// What a request's `Authorization` headers hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authorization<'a> {
    /// None.
    Absent,
    /// One, with this text.
    One(&'a [u8]),
    /// More than one, which presents no one credential.
    Several,
}

/// Why a request has no principal: it is refused, and learns nothing else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoPrincipal {
    /// It is to present a credential, and presents none.
    Unauthenticated,
    /// Its credential fails this check.
    CredentialRefused(Check),
    /// It would be given the development identity, and a page of another origin makes it.
    ForeignOrigin,
}

/// What a server knows of credentials: those that its settings list, and its mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gate {
    /// The listed credentials.
    pub listed: Listed,
    /// The mode.
    pub mode: Mode,
}

impl Gate {
    /// Returns the principal of a request whose `Authorization` headers hold `authorization` and whose `Origin` header holds `origin`, where it has one.
    ///
    /// A credential in the header is checked, and the origin rule does not judge it: a page of another origin holds no credential. A request with none is given the development identity in development mode where the rule lets it be.
    ///
    /// # Errors
    ///
    /// [`NoPrincipal`] where the request has none.
    pub fn principal(
        &self,
        authorization: Authorization<'_>,
        origin: Option<&[u8]>,
    ) -> Result<Principal, NoPrincipal> {
        let header = match authorization {
            Authorization::One(header) => header,
            Authorization::Several => return Err(NoPrincipal::CredentialRefused(Check::Form)),
            Authorization::Absent => {
                return match &self.mode {
                    Mode::Production => Err(NoPrincipal::Unauthenticated),
                    Mode::Development(own) if own.admits(origin) => Ok(Principal::development()),
                    Mode::Development(_) => Err(NoPrincipal::ForeignOrigin),
                };
            }
        };
        let credential = presented(header).map_err(NoPrincipal::CredentialRefused)?;
        if is_listed_form(credential) {
            return self
                .listed
                .find(credential)
                .ok_or(NoPrincipal::CredentialRefused(Check::Listed));
        }
        Err(NoPrincipal::CredentialRefused(signed(credential)))
    }
}
