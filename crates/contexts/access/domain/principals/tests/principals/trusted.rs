// SPDX-License-Identifier: Apache-2.0
//! An identity provider that a test's server trusts, and credentials as it writes them, whose signature means nothing: what its keys say of one is the test's to give; and the principal that a gate knows a request by with nothing to prove.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use access::{Check, Role};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kinegraph_principals::{
    Authorization, ClaimValue, Gate, Gives, IdentityProvider, IdentityProviders, Listed, Mode,
    NoPrincipal, Presented, Principal, Proof, Required, RoleGiven, SpaceGiven,
};
use serde_json::{Value, json};

/// The server's clock in the tests, in seconds from the first of 1970.
pub(crate) const NOW: u32 = 1_800_000_000;

/// Returns the instant [`NOW`].
pub(crate) fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(NOW.into())
}

/// Returns the identity provider `https://ci.example.com`, whose credentials say a repository and a space, and give a role by the groups that they list.
pub(crate) fn provider() -> IdentityProvider {
    let gives = |group: &str, role| Gives {
        value: ClaimValue::Text(group.to_owned()),
        role,
    };
    IdentityProvider {
        issuer: "https://ci.example.com".to_owned(),
        audience: "kinegraph".to_owned(),
        prefix: "ci".parse().unwrap(),
        name: IdentityProvider::NAME.to_owned(),
        required: vec![Required {
            claim: "repository".to_owned(),
            value: ClaimValue::Text("shop/orders".to_owned()),
        }],
        space: SpaceGiven::Claim("space".to_owned()),
        role: RoleGiven::Claim {
            claim: "groups".to_owned(),
            gives: vec![
                gives("releases", Role::Admin),
                gives("support", Role::Operator),
            ],
        },
    }
}

/// Returns the header of a credential of [`provider`].
pub(crate) fn header() -> Value {
    json!({"alg": "ES256", "kid": "first", "typ": "JWT"})
}

/// Returns the claims of a credential of [`provider`] that passes every check at [`NOW`].
pub(crate) fn claims() -> Value {
    json!({
        "iss": "https://ci.example.com",
        "aud": "kinegraph",
        "sub": "deploy",
        "exp": NOW + 300,
        "nbf": NOW - 300,
        "iat": NOW - 300,
        "repository": "shop/orders",
        "space": "north",
        "groups": ["support"],
    })
}

/// Returns a compact JSON Web Signature whose header and claims are the texts `header` and `claims`.
pub(crate) fn compact(header: &str, claims: &str) -> String {
    let [header, claims, signature] =
        [header, claims, "signature"].map(|part| URL_SAFE_NO_PAD.encode(part));
    format!("{header}.{claims}.{signature}")
}

/// Returns what a server in production that trusts `provider` alone makes of `credential`, whose signature the identity provider's keys say `proof` of.
pub(crate) fn judged(
    provider: IdentityProvider,
    credential: &str,
    proof: Proof,
) -> Result<Principal, NoPrincipal> {
    let gate = Gate {
        listed: Listed::default(),
        identity_providers: IdentityProviders::new([provider]).unwrap(),
        mode: Mode::Production,
    };
    let header = format!("Bearer {credential}");
    match gate.principal(Authorization::One(header.as_bytes()), None)? {
        Presented::Known(principal) => Ok(principal),
        Presented::Unproved(unproved) => unproved.principal(proof),
    }
}

/// Returns what a server that trusts `provider` makes at [`NOW`] of a credential of the claims that `claims` writes, its signature proved.
pub(crate) fn proved(provider: IdentityProvider, claims: &str) -> Result<Principal, NoPrincipal> {
    let credential = compact(&header().to_string(), claims);
    judged(provider, &credential, Proof::Proved { at: now() })
}

/// Returns the principal that `gate` knows a request by whose `Authorization` headers hold `authorization` and whose `Origin` header holds `origin`.
///
/// # Panics
///
/// Where the request's credential is a signed one that is to be proved.
pub(crate) fn known(
    gate: &Gate,
    authorization: Authorization<'_>,
    origin: Option<&[u8]>,
) -> Result<Principal, NoPrincipal> {
    match gate.principal(authorization, origin)? {
        Presented::Known(principal) => Ok(principal),
        Presented::Unproved(unproved) => panic!("nothing proves {unproved:?}"),
    }
}

/// Returns the refusal of a credential that fails `check`.
pub(crate) const fn refused(check: Check) -> Result<Principal, NoPrincipal> {
    Err(NoPrincipal::CredentialRefused(check))
}

/// Returns `claims` with the claim `name` as the JSON text `value` writes it, in place of its own.
pub(crate) fn with(claims: &Value, name: &str, value: &str) -> String {
    let mut others = claims.clone();
    others.as_object_mut().unwrap().remove(name);
    let others = others.to_string();
    let name = json!(name);
    format!("{{{name}:{value},{}", others.strip_prefix('{').unwrap())
}

/// Returns `claims` without the claim `name`.
pub(crate) fn without(claims: &Value, name: &str) -> String {
    let mut others = claims.clone();
    others.as_object_mut().unwrap().remove(name);
    others.to_string()
}
