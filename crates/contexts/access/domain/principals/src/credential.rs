// SPDX-License-Identifier: Apache-2.0
//! A credential, as a request presents it, and the checks that it is put to (principals §2).
//!
//! A credential of the listed form is looked up by the SHA-256 of the text presented, and any other is checked as a signed one. A signed credential is checked in the page's order, to its first failure. Until the settings name an identity provider, every one fails by the check `issuer` at the latest: none has its `iss`.

use std::collections::BTreeMap;

use access::{Check, Role};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Map, Value};
use sha2::{Digest as _, Sha256};

use crate::{Principal, Scope};

/// The most bytes of a credential: a longer one fails the check `form` before anything else of it is read (principals §2).
pub const LONGEST: usize = 8_192;

/// The fewest characters of a listed credential: 32 bytes, written in base64url with no padding (principals §2.3).
const SHORTEST_LISTED: usize = 43;

/// A credential that the settings list (principals §2.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedCredential {
    /// Its name, which its principal's name ends with.
    pub name: String,
    /// The role that it gives.
    pub role: Role,
    /// The spaces that it is for.
    pub scope: Scope,
    /// The SHA-256 of the credential, as it is presented.
    pub sha256: [u8; 32],
}

/// The listed credentials of a server, each found by its SHA-256.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listed(BTreeMap<[u8; 32], ListedCredential>);

impl FromIterator<ListedCredential> for Listed {
    /// Lists `credentials`. A server's settings list no two of one SHA-256, which its start refuses; where two are given here, the last is kept.
    fn from_iter<I: IntoIterator<Item = ListedCredential>>(credentials: I) -> Self {
        Self(
            credentials
                .into_iter()
                .map(|credential| (credential.sha256, credential))
                .collect(),
        )
    }
}

impl Listed {
    /// Returns the principal of the listed credential that `credential` is, or none where the settings list none with its SHA-256.
    #[must_use]
    pub fn find(&self, credential: &str) -> Option<Principal> {
        let sha256: [u8; 32] = Sha256::digest(credential.as_bytes()).into();
        let listed = self.0.get(&sha256)?;
        Some(Principal::listed(
            &listed.name,
            listed.role,
            listed.scope.clone(),
        ))
    }
}

/// Returns the credential that the text of an `Authorization` header presents: the word `Bearer`, in any case of letters, a space, and the credential.
///
/// # Errors
///
/// [`Check::Form`] where the header is not written so, or its credential is longer than [`LONGEST`]. An empty credential fails the same check as a signed one.
pub(crate) fn presented(header: &[u8]) -> Result<&str, Check> {
    let text = std::str::from_utf8(header).map_err(|_| Check::Form)?;
    let (scheme, credential) = text.split_once(' ').ok_or(Check::Form)?;
    if !scheme.eq_ignore_ascii_case("bearer") || credential.len() > LONGEST {
        return Err(Check::Form);
    }
    Ok(credential)
}

/// Returns whether `credential` has a listed credential's form: 43 characters or more of letters, digits, `-` and `_`.
pub(crate) fn is_listed_form(credential: &str) -> bool {
    credential.len() >= SHORTEST_LISTED
        && credential
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Returns the first check of principals §2.1 that `credential`, checked as a signed credential, fails.
///
/// Checks 1 to 3 are made: `form`, `algorithm` and `issuer`. No identity provider is in the settings yet, so none has the credential's `iss`, and every credential that passes the first two fails the third.
pub(crate) fn signed(credential: &str) -> Check {
    let mut parts = credential.split('.');
    let (Some(header), Some(claims), Some(signature), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Check::Form;
    };
    let (Some(header), Some(_claims), Ok(_signature)) = (
        object(header),
        object(claims),
        URL_SAFE_NO_PAD.decode(signature),
    ) else {
        return Check::Form;
    };
    let Some("RS256" | "ES256") = header.get("alg").and_then(Value::as_str) else {
        return Check::Algorithm;
    };
    Check::Issuer
}

/// Returns the JSON object that one part of a compact JSON Web Signature writes in base64url, or none where it writes none.
fn object(part: &str) -> Option<Map<String, Value>> {
    let bytes = URL_SAFE_NO_PAD.decode(part).ok()?;
    match serde_json::from_slice(&bytes).ok()? {
        Value::Object(object) => Some(object),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            None
        }
    }
}
