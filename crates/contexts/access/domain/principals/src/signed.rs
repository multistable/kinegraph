// SPDX-License-Identifier: Apache-2.0
//! A signed credential, and the checks that it is put to, in the page's order and to its first failure (principals §2.1).
//!
//! The types hold the order. [`unproved`] makes the first three checks, which need no key, and gives an [`Unproved`], which says what is to be proved, a [`Signed`], and hands out nothing of the credential's claims. Only [`Unproved::principal`] reads them, and only where it is given [`Proof::Proved`], with the instant at which the signature was proved: the fourth and the fifth check are that proof's answer, and the others follow it.
//!
//! Of the credential's header `alg` and `kid` are read, and nothing that says where a key is. A header that names a parameter twice, or that says by `crit` that a parameter must be understood, fails the check `form`: the one is no header, and the other asks for what is not understood here (RFC 7515 §4, §4.1.11). A credential whose header names no `kid`, or one that is no text, fails the check `key`, since no key that counts is without one, and nothing is read for it.
//!
//! Of the claims, `iss` alone is read before the signature is proved. Claims that are no JSON object have no `iss`, and fail the check `issuer`. A claim that is named twice has no one value, and fails the check that reads it; one that nothing reads fails none. A refusal says the check alone, and never which of its causes it was.

use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use access::{Check, Role, Space};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

use crate::identity_provider::Gives;
use crate::members::{Members, NoOneValue};
use crate::{
    IdentityProvider, IdentityProviders, NoPrincipal, Prefix, Principal, RoleGiven, SpaceGiven,
    Spaces,
};

/// The most seconds by which the server's clock may be past a credential's end, or short of its beginning (principals §2.1, 7).
const LEEWAY: f64 = 30.0;

/// The first second of the year 0 and the first past the year 9999, counted from that of 1970: an instant is at the one or after it, and before the other (types §2.6).
const INSTANTS: (f64, f64) = (-62_167_219_200.0, 253_402_300_800.0);

/// The algorithm by which a credential is signed: one of the two that a server takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Algorithm {
    /// `RS256`: an RSA key, by PKCS #1 v1.5 with SHA-256 (RFC 7518 §3.3).
    Rs256,
    /// `ES256`: a key on the curve P-256, with SHA-256 (RFC 7518 §3.4).
    Es256,
}

impl Algorithm {
    /// Returns the algorithm that a header's `alg` names, or none where it names another.
    fn named(alg: &str) -> Option<Self> {
        match alg {
            "RS256" => Some(Self::Rs256),
            "ES256" => Some(Self::Es256),
            _ => None,
        }
    }
}

/// What an identity provider's key is to prove: that it signed these bytes.
///
/// Its `Debug` names the identity provider by its prefix, and the algorithm, and never writes what the credential holds: its `kid`, the bytes and the signature.
#[derive(Clone, PartialEq, Eq)]
pub struct Signed {
    /// The identity provider, by its prefix.
    pub prefix: Prefix,
    /// The key, by its `kid`.
    pub kid: String,
    /// The algorithm.
    pub algorithm: Algorithm,
    /// The bytes that were signed.
    pub bytes: Vec<u8>,
    /// The signature.
    pub signature: Vec<u8>,
}

impl fmt::Debug for Signed {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            prefix,
            kid: _,
            algorithm,
            bytes: _,
            signature: _,
        } = self;
        formatter
            .debug_struct("Signed")
            .field("prefix", prefix)
            .field("algorithm", algorithm)
            .finish_non_exhaustive()
    }
}

/// What an identity provider's keys say of a [`Signed`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Proof {
    /// The key signed the bytes.
    Proved {
        /// The instant at which that was found, by the server's clock: the one that the credential's own instants are judged against.
        at: SystemTime,
    },
    /// The keys hold one of that `kid`, and it does not prove the signature.
    NotProved,
    /// The keys hold none of that `kid`.
    NoSuchKey,
    /// The keys cannot be read, so nothing is known of the credential.
    Unread,
}

/// A signed credential that passed each check that needs no key, and that nothing proves. It gives what is to be proved, and nothing that its claims say.
pub struct Unproved<'g> {
    /// The identity provider that its `iss` names.
    provider: &'g IdentityProvider,
    /// What is to be proved.
    signed: Signed,
    /// Its claims, which nothing reads before its signature is proved.
    claims: Members,
}

impl fmt::Debug for Unproved<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            provider: _,
            signed,
            claims: _,
        } = self;
        formatter
            .debug_struct("Unproved")
            .field("signed", signed)
            .finish_non_exhaustive()
    }
}

/// Returns `credential`, checked as a signed credential of one of `trusted` as far as that needs no key: its form, its algorithm, its issuer, and that it names a key.
///
/// # Errors
///
/// The first [`Check`] that it fails.
pub(crate) fn unproved<'g>(
    credential: &str,
    trusted: &'g IdentityProviders,
) -> Result<Unproved<'g>, Check> {
    let (signed, signature) = credential.rsplit_once('.').ok_or(Check::Form)?;
    let (header, claims) = signed.split_once('.').ok_or(Check::Form)?;
    let header = Members::read(&decoded(header)?).ok_or(Check::Form)?;
    let claims = decoded(claims)?;
    let signature = decoded(signature)?;
    if header.repeat() || header.hold("crit") {
        return Err(Check::Form);
    }
    let algorithm = (header.text("alg").as_deref())
        .and_then(Algorithm::named)
        .ok_or(Check::Algorithm)?;
    let claims = Members::read(&claims).ok_or(Check::Issuer)?;
    let provider = (claims.text("iss"))
        .and_then(|issuer| trusted.of(&issuer))
        .ok_or(Check::Issuer)?;
    let kid = header.text("kid").ok_or(Check::Key)?;
    Ok(Unproved {
        provider,
        signed: Signed {
            prefix: provider.prefix.clone(),
            kid,
            algorithm,
            bytes: signed.as_bytes().to_vec(),
            signature,
        },
        claims,
    })
}

impl Unproved<'_> {
    /// Returns what is to be proved of the credential before anything else of it is read.
    #[must_use]
    pub const fn signed(&self) -> &Signed {
        &self.signed
    }

    /// Returns the principal of the credential, of whose signature `proof` is what the identity provider's keys say.
    ///
    /// # Errors
    ///
    /// [`NoPrincipal`] where the signature is not proved, whatever the claims say; and where it is, with the first check that they fail.
    pub fn principal(&self, proof: Proof) -> Result<Principal, NoPrincipal> {
        let checked = match proof {
            Proof::Unread => return Err(NoPrincipal::KeysUnavailable),
            Proof::NoSuchKey => Err(Check::Key),
            Proof::NotProved => Err(Check::Signature),
            Proof::Proved { at } => self.claimed(at),
        };
        checked.map_err(NoPrincipal::CredentialRefused)
    }

    /// Returns the principal that the claims name, judged at the instant `at`, or the first check that they fail: the sixth to the tenth.
    fn claimed(&self, at: SystemTime) -> Result<Principal, Check> {
        self.audience()?;
        self.instants(at)?;
        let name = self.name()?;
        let spaces = self.spaces()?;
        let role = self.role()?;
        Ok(Principal::signed(
            &self.provider.prefix,
            &name,
            role,
            spaces,
        ))
    }

    /// Returns the value of the claim `name`, or the check `check` where it is missing or has no one value.
    fn claim(&self, name: &str, check: Check) -> Result<Value, Check> {
        match self.claims.value(name) {
            Ok(Some(value)) => Ok(value),
            Ok(None) | Err(NoOneValue) => Err(check),
        }
    }

    /// Checks that `aud`, a text or a list of texts, holds the identity provider's audience.
    fn audience(&self) -> Result<(), Check> {
        let aud = self.claim("aud", Check::Audience)?;
        let held =
            (each(&aud).iter()).any(|aud| aud.as_str() == Some(self.provider.audience.as_str()));
        held.then_some(()).ok_or(Check::Audience)
    }

    /// Checks that the instant `at` is not past `exp`, nor short of `nbf`, where there is one, nor of `iat`, each by more than [`LEEWAY`].
    fn instants(&self, at: SystemTime) -> Result<(), Check> {
        let now = match at.duration_since(UNIX_EPOCH) {
            Ok(since) => since.as_secs_f64(),
            Err(before) => -before.duration().as_secs_f64(),
        };
        let exp = self.instant("exp", Check::Expired)?;
        if exp.is_none_or(|exp| now - exp > LEEWAY) {
            return Err(Check::Expired);
        }
        let nbf = self.instant("nbf", Check::Early)?;
        if nbf.is_some_and(|nbf| nbf - now > LEEWAY) {
            return Err(Check::Early);
        }
        let iat = self.instant("iat", Check::Issued)?;
        if iat.is_none_or(|iat| iat - now > LEEWAY) {
            return Err(Check::Issued);
        }
        Ok(())
    }

    /// Returns the instant that the claim `name` is, in seconds from the first of 1970, or none where there is no such claim; or the check `check` where the claim is no number, or a number that is no instant.
    fn instant(&self, name: &str, check: Check) -> Result<Option<f64>, Check> {
        let Some(value) = self.claims.value(name).map_err(|NoOneValue| check)? else {
            return Ok(None);
        };
        let (first, past) = INSTANTS;
        (value.as_f64())
            .filter(|seconds| (first..past).contains(seconds))
            .map(Some)
            .ok_or(check)
    }

    /// Returns the text that names the principal, once each required claim has its value.
    fn name(&self) -> Result<String, Check> {
        for required in &self.provider.required {
            let value = self.claim(&required.claim, Check::Claims)?;
            if !required.value.is(&value) {
                return Err(Check::Claims);
            }
        }
        (self.claims.text(&self.provider.name))
            .filter(|name| !name.is_empty() && !name.contains('\0'))
            .ok_or(Check::Claims)
    }

    /// Returns the spaces that the credential is for.
    fn spaces(&self) -> Result<Spaces, Check> {
        match &self.provider.space {
            SpaceGiven::Same(spaces) => Ok(spaces.clone()),
            SpaceGiven::Claim(claim) => (self.claims.text(claim))
                .and_then(|name| name.parse::<Space>().ok())
                .map(Spaces::One)
                .ok_or(Check::Space),
        }
    }

    /// Returns the role that the credential gives.
    fn role(&self) -> Result<Role, Check> {
        match &self.provider.role {
            RoleGiven::Same(role) => Ok(*role),
            RoleGiven::Claim { claim, gives } => {
                let values = self.claim(claim, Check::Role)?;
                Gives::first(gives, each(&values)).ok_or(Check::Role)
            }
        }
    }
}

/// Returns each value of a claim: the items of a list, or the one value that it is.
fn each(claim: &Value) -> &[Value] {
    match claim {
        Value::Array(items) => items,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            std::slice::from_ref(claim)
        }
    }
}

/// Returns the bytes that one part of a credential writes in base64url, or the check `form` where it writes none.
fn decoded(part: &str) -> Result<Vec<u8>, Check> {
    URL_SAFE_NO_PAD.decode(part).map_err(|_| Check::Form)
}
