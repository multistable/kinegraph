// SPDX-License-Identifier: Apache-2.0
//! A credential read from a request's `Authorization` header: its form, and a listed one found by its SHA-256 (principals §2, §2.3).

use access::{Check, Role};
use kinegraph_principals::{
    Authorization, Gate, IdentityProviders, Listed, ListedCredential, Mode, NoPrincipal, Principal,
    Repeated, Spaces,
};
use sha2::{Digest as _, Sha256};

use crate::trusted::known;

/// A listed credential of 43 characters.
const WORKER: &str = "w0rker-credential_of-forty-three-characters";

/// A listed credential of 64 characters, whose first 43 are no credential.
const LONGER: &str = "l0nger-credential_of-sixty-four-characters_which-its-prefix-isnt";

/// Returns the listed credential named `name`, which gives `role` in every space and is presented as `credential`.
fn listed(name: &str, role: Role, credential: &str) -> ListedCredential {
    ListedCredential {
        name: name.to_owned(),
        role,
        spaces: Spaces::Every,
        sha256: Sha256::digest(credential.as_bytes()).into(),
    }
}

/// Returns a gate in production mode that lists [`WORKER`] as a worker's for every space, and [`LONGER`] as an operator's; or none where they cannot be listed.
fn gate() -> Option<Gate> {
    Some(Gate {
        listed: Listed::new([
            listed("runner", Role::Worker, WORKER),
            listed("longer", Role::Operator, LONGER),
        ])
        .ok()?,
        identity_providers: IdentityProviders::default(),
        mode: Mode::Production,
    })
}

/// Returns what the gate makes of a request whose one `Authorization` header is `header`, or none where the gate cannot be built.
fn presented(header: &str) -> Option<Result<Principal, NoPrincipal>> {
    Some(known(&gate()?, Authorization::One(header.as_bytes()), None))
}

/// A listed credential is found by the SHA-256 of all of it, whatever case the word `Bearer` is written in, and one that the settings do not list is refused by the check `listed`.
///
/// Scenario: the listed worker's credential is presented after `Bearer`, `bearer` and `BEARER`; then another of the listed form, one character changed; then a listed credential of 64 characters, and its first 43 alone.
///
/// Expected behavior:
/// - the three are the principal `listed:runner`, a worker in every space;
/// - the other fails the check `listed`;
/// - the credential of 64 characters is `listed:longer`, and its first 43 fail the check `listed`.
#[test]
fn a_listed_credential_is_found_by_its_sha256() {
    for scheme in ["Bearer", "bearer", "BEARER"] {
        let principal = presented(&format!("{scheme} {WORKER}")).unwrap().unwrap();
        assert_eq!(
            principal,
            Principal::listed("runner", Role::Worker, Spaces::Every)
        );
        assert_eq!(principal.name(), "listed:runner");
    }

    let other = WORKER.replace('w', "v");
    assert_eq!(
        presented(&format!("Bearer {other}")).unwrap(),
        Err(NoPrincipal::CredentialRefused(Check::Listed))
    );

    assert_eq!(
        presented(&format!("Bearer {LONGER}")).unwrap(),
        Ok(Principal::listed("longer", Role::Operator, Spaces::Every))
    );
    assert_eq!(
        presented(&format!("Bearer {}", LONGER.get(..43).unwrap())).unwrap(),
        Err(NoPrincipal::CredentialRefused(Check::Listed))
    );
}

/// Credentials are listed only where no two have one name or one SHA-256 (principals §6.4), and each repeat is said with the place of the first: a principal would otherwise be two credentials', or one presented credential either of two.
///
/// Scenario: a list of five credentials is listed: the third and the fourth with the SHA-256 of the first, under other names, and the fifth under the second's name, with a SHA-256 of its own; then the first two alone, in their order.
///
/// Expected behavior:
/// - the first list is refused with three repeats, in its order: the SHA-256 of 0 at 2 and at 3, and the name of 1 at 4;
/// - the second is listed, holds the two in their order, and finds each by its credential.
#[test]
fn credentials_of_one_name_or_one_sha256_are_not_listed() {
    let repeated = Listed::new([
        listed("runner", Role::Worker, WORKER),
        listed("longer", Role::Operator, LONGER),
        listed("again", Role::Admin, WORKER),
        listed("once-more", Role::Viewer, WORKER),
        listed(
            "longer",
            Role::Viewer,
            "another-credential_of-forty-three-characters",
        ),
    ]);

    assert_eq!(
        repeated,
        Err(vec![
            Repeated::Sha256 { first: 0, again: 2 },
            Repeated::Sha256 { first: 0, again: 3 },
            Repeated::Name { first: 1, again: 4 },
        ])
    );
    let both = [
        listed("runner", Role::Worker, WORKER),
        listed("longer", Role::Operator, LONGER),
    ];
    let once = Listed::new(both.clone()).unwrap();
    assert_eq!(once.in_order(), both);
    assert_eq!(
        once.find(WORKER),
        Some(Principal::listed("runner", Role::Worker, Spaces::Every))
    );
    assert_eq!(
        once.find(LONGER),
        Some(Principal::listed("longer", Role::Operator, Spaces::Every))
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
    let longest = format!("Bearer {}", "a".repeat(8_193));
    for header in [
        format!("Basic {WORKER}"),
        "Bearer".to_owned(),
        "Bearer ".to_owned(),
        format!("Bearer  {WORKER}"),
        format!("Bearer{WORKER}"),
        longest,
    ] {
        assert_eq!(
            presented(&header).unwrap(),
            Err(NoPrincipal::CredentialRefused(Check::Form)),
            "{header:.20}"
        );
    }
    assert_eq!(
        known(
            &gate().unwrap(),
            Authorization::One(b"Bearer \xff\xfe"),
            None
        ),
        Err(NoPrincipal::CredentialRefused(Check::Form))
    );
    assert_eq!(
        known(&gate().unwrap(), Authorization::Several, None),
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
        presented(&format!("Bearer {}", "a".repeat(8_192))).unwrap(),
        Err(NoPrincipal::CredentialRefused(Check::Listed))
    );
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
        known(&gate().unwrap(), Authorization::Absent, None),
        Err(NoPrincipal::Unauthenticated)
    );
}
