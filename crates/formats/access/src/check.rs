// SPDX-License-Identifier: Apache-2.0
//! A credential's longest (principals §2), and its checks, by the names that principals §2.1 and §2.3 give them.
//!
//! A credential that fails one is refused as `credential_refused`, and the refusal names the check and nothing else: neither what was expected nor what the credential holds.

use schemars::JsonSchema;
use serde::Serialize;

/// The most bytes of a credential (principals §2): a longer one fails the check [`Check::Form`] before anything else of it is read.
pub const LONGEST_CREDENTIAL: usize = 8_192;

/// A check of a credential: those of a signed credential in their order (principals §2.1), then that of a listed one (§2.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Check {
    /// The credential is a compact JSON Web Signature of 8 KiB at most. A credential longer than that fails it before anything else of it is read.
    Form,
    /// Its header names `RS256` or `ES256`.
    Algorithm,
    /// An identity provider of the settings has its `iss`.
    Issuer,
    /// That identity provider's keys hold one with its `kid`.
    Key,
    /// The key proves it.
    Signature,
    /// Its `aud` holds the identity provider's audience.
    Audience,
    /// The server's clock is not past its `exp` by more than 30 seconds, and it has an `exp`.
    Expired,
    /// The server's clock is not short of its `nbf` by more than 30 seconds, where it has one.
    Early,
    /// The server's clock is not short of its `iat` by more than 30 seconds, and it has an `iat`.
    Issued,
    /// The required claims have the values given, and the claim that names the principal is there, is not empty and holds no U+0000.
    Claims,
    /// The claim that holds its space is there, and is a space's name.
    Space,
    /// The claim that gives its role is there, and one of its values gives one.
    Role,
    /// The settings list a credential with the SHA-256 of a credential of the listed form.
    Listed,
}

impl Check {
    /// Every check, in the page's order.
    pub const ALL: [Self; 13] = [
        Self::Form,
        Self::Algorithm,
        Self::Issuer,
        Self::Key,
        Self::Signature,
        Self::Audience,
        Self::Expired,
        Self::Early,
        Self::Issued,
        Self::Claims,
        Self::Space,
        Self::Role,
        Self::Listed,
    ];
}
