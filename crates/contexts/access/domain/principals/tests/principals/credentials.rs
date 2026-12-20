// SPDX-License-Identifier: Apache-2.0
//! A credential read from a request's `Authorization` header: its form, a listed one found by its SHA-256, and a signed one checked to its first failure (principals §2).

use access::{Check, Role};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use kinegraph_principals::{
    Authorization, Gate, LONGEST, Listed, ListedCredential, Mode, NoPrincipal, Principal, Scope,
};
use sha2::{Digest as _, Sha256};

/// A listed credential of 43 characters.
const WORKER: &str = "w0rker-credential_of-forty-three-characters";

/// Returns a gate in production mode that lists [`WORKER`] as a worker's for every space.
fn gate() -> Gate {
    Gate {
        listed: Listed::from_iter([ListedCredential {
            name: "runner".to_owned(),
            role: Role::Worker,
            scope: Scope::Every,
            sha256: Sha256::digest(WORKER.as_bytes()).into(),
        }]),
        mode: Mode::Production,
    }
}

/// Returns what the gate makes of a request whose one `Authorization` header is `header`.
fn presented(header: &str) -> Result<Principal, NoPrincipal> {
    gate().principal(Authorization::One(header.as_bytes()), None)
}

/// Returns a compact JSON Web Signature whose header and claims are `header` and `claims`, with a signature of no meaning.
fn signed(header: &str, claims: &str) -> String {
    format!(
        "{}.{}.{}",
        URL_SAFE_NO_PAD.encode(header),
        URL_SAFE_NO_PAD.encode(claims),
        URL_SAFE_NO_PAD.encode(b"signature")
    )
}

/// A listed credential is found by its SHA-256, whatever case the word `Bearer` is written in, and one that the settings do not list is refused by the check `listed`.
///
/// Scenario: the listed worker's credential is presented after `Bearer`, `bearer` and `BEARER`, and another of the listed form, one character changed, is presented.
///
/// Expected behavior:
/// - the three are the principal `listed:runner`, a worker in every space;
/// - the other fails the check `listed`.
#[test]
fn a_listed_credential_is_found_by_its_sha256() {
    for scheme in ["Bearer", "bearer", "BEARER"] {
        let principal = presented(&format!("{scheme} {WORKER}")).unwrap();
        assert_eq!(
            principal,
            Principal::listed("runner", Role::Worker, Scope::Every)
        );
        assert_eq!(principal.name(), "listed:runner");
    }

    let other = WORKER.replace('w', "v");
    assert_eq!(
        presented(&format!("Bearer {other}")),
        Err(NoPrincipal::CredentialRefused(Check::Listed))
    );
}

/// A header that is not written `Bearer`, a space and a credential of 8 KiB at most fails the check `form`, and so do several headers.
///
/// Scenario: headers of another scheme, with no credential, with two spaces, with a credential one byte past 8 KiB, and with bytes that are not UTF-8 are presented; then two headers are.
///
/// Expected behavior:
/// - each fails the check `form`, as do the two headers.
#[test]
fn a_header_of_another_form_fails_the_check_form() {
    let longest = format!("Bearer {}", "a".repeat(LONGEST + 1));
    for header in [
        format!("Basic {WORKER}"),
        "Bearer".to_owned(),
        "Bearer ".to_owned(),
        format!("Bearer  {WORKER}"),
        format!("Bearer{WORKER}"),
        longest,
    ] {
        assert_eq!(
            presented(&header),
            Err(NoPrincipal::CredentialRefused(Check::Form)),
            "{header:.20}"
        );
    }
    assert_eq!(
        gate().principal(Authorization::One(b"Bearer \xff\xfe"), None),
        Err(NoPrincipal::CredentialRefused(Check::Form))
    );
    assert_eq!(
        gate().principal(Authorization::Several, None),
        Err(NoPrincipal::CredentialRefused(Check::Form))
    );
}

/// A credential of exactly 8 KiB is read, and one of the listed form that long is looked up.
///
/// Scenario: a credential of 8,192 characters of the listed form is presented.
///
/// Expected behavior:
/// - it fails the check `listed`, not `form`: it was read and looked up.
#[test]
fn a_credential_at_its_bound_is_read() {
    assert_eq!(
        presented(&format!("Bearer {}", "a".repeat(LONGEST))),
        Err(NoPrincipal::CredentialRefused(Check::Listed))
    );
}

/// A credential that is not of the listed form is checked as a signed one, to its first failure: its form, its algorithm, then its issuer, which no identity provider of the settings has yet.
///
/// Scenario: credentials are presented that are shorter than a listed one, hold two parts, hold a part that is not base64url, hold a header that is not a JSON object, name the algorithm `HS256` or none, and name `RS256` and `ES256`.
///
/// Expected behavior:
/// - the first five fail `form`; the two of another algorithm fail `algorithm`; the last two fail `issuer`.
#[test]
fn a_signed_credential_is_checked_to_its_first_failure() {
    let rs256 = signed(r#"{"alg":"RS256","kid":"a"}"#, r#"{"iss":"https://id"}"#);
    let refused = |credential: &str| match presented(&format!("Bearer {credential}")) {
        Err(NoPrincipal::CredentialRefused(check)) => Some(check),
        Ok(_) | Err(NoPrincipal::Unauthenticated | NoPrincipal::ForeignOrigin) => None,
    };

    for (credential, check) in [
        ("short".to_owned(), Check::Form),
        (rs256.rsplit_once('.').unwrap().0.to_owned(), Check::Form),
        (format!("{rs256}!"), Check::Form),
        (signed("[]", "{}"), Check::Form),
        (signed(r#"{"alg":"RS256"}"#, "1"), Check::Form),
        (signed(r#"{"alg":"HS256"}"#, "{}"), Check::Algorithm),
        (signed(r#"{"typ":"JWT"}"#, "{}"), Check::Algorithm),
        (rs256.clone(), Check::Issuer),
        (signed(r#"{"alg":"ES256"}"#, "{}"), Check::Issuer),
    ] {
        assert_eq!(refused(&credential), Some(check), "{credential}");
    }
}

/// A request with no credential is refused in production mode.
///
/// Scenario: a request with no `Authorization` header and no `Origin` header comes to a server in production mode.
///
/// Expected behavior:
/// - it is `unauthenticated`.
#[test]
fn production_refuses_a_request_with_no_credential() {
    assert_eq!(
        gate().principal(Authorization::Absent, None),
        Err(NoPrincipal::Unauthenticated)
    );
}
