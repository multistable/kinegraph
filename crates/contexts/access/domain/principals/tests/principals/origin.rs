// SPDX-License-Identifier: Apache-2.0
//! The development identity and the origin rule (principals §2.4, API §3).

use access::{Check, Role};
use kinegraph_principals::{
    Authorization, Gate, Listed, ListedCredential, Mode, NoPrincipal, OwnAddresses, Principal,
    Scope,
};
use sha2::{Digest as _, Sha256};

/// A listed credential of 43 characters.
const VIEWER: &str = "v1ewer-credential_of-forty-three-characters";

/// Returns a gate in development mode, whose own addresses are `own`, and that lists [`VIEWER`].
fn gate(own: OwnAddresses) -> Gate {
    Gate {
        listed: Listed::from_iter([ListedCredential {
            name: "watch".to_owned(),
            role: Role::Viewer,
            scope: Scope::Every,
            sha256: Sha256::digest(VIEWER.as_bytes()).into(),
        }]),
        mode: Mode::Development(own),
    }
}

/// A request with no credential is the development identity where it has no `Origin` header, or the server's own, in any case of letters.
///
/// Scenario: a server in development mode on port 5463 that its settings say no address of takes requests with no credential: with no `Origin`, and with each of its three own origins, one of them also in capitals.
///
/// Expected behavior:
/// - each is `dev`.
#[test]
fn a_request_with_no_credential_is_dev_from_the_servers_own_origin() {
    let gate = gate(OwnAddresses::local(5463));

    for origin in [
        None,
        Some("http://127.0.0.1:5463"),
        Some("http://localhost:5463"),
        Some("http://[::1]:5463"),
        Some("HTTP://LOCALHOST:5463"),
    ] {
        assert_eq!(
            gate.principal(Authorization::Absent, origin.map(str::as_bytes)),
            Ok(Principal::development()),
            "{origin:?}"
        );
    }
}

/// A request that would be the development identity is refused from any other origin: another port, another host, another scheme, `null`, or one that only begins as the server's own.
///
/// Scenario: a server in development mode on port 5463 takes requests with no credential from six other origins; then one whose settings give its address takes one from `http://localhost:5463`.
///
/// Expected behavior:
/// - each is `foreign_origin`, the last too: where the settings give an address, it alone is the server's own.
#[test]
fn dev_is_refused_from_a_foreign_origin() {
    let local = gate(OwnAddresses::local(5463));
    for origin in [
        "http://localhost:8080",
        "http://localhost",
        "https://localhost:5463",
        "http://evil.example",
        "null",
        "http://localhost:54630",
    ] {
        assert_eq!(
            local.principal(Authorization::Absent, Some(origin.as_bytes())),
            Err(NoPrincipal::ForeignOrigin),
            "{origin}"
        );
    }

    let addressed = gate(OwnAddresses::new(vec![
        "https://kinegraph.example".to_owned(),
    ]));
    assert_eq!(
        addressed.principal(Authorization::Absent, Some(b"https://kinegraph.example")),
        Ok(Principal::development())
    );
    assert_eq!(
        addressed.principal(Authorization::Absent, Some(b"http://localhost:5463")),
        Err(NoPrincipal::ForeignOrigin)
    );
}

/// A credential in the header is checked whatever the origin, and is never the development identity.
///
/// Scenario: a server in development mode takes the listed viewer's credential from a foreign origin, and a credential that fails a check from its own.
///
/// Expected behavior:
/// - the first is `listed:watch`: a page of another origin holds no credential;
/// - the second fails its check, and is not `dev`.
#[test]
fn a_credential_is_checked_and_never_becomes_dev() {
    let gate = gate(OwnAddresses::local(5463));
    let header = format!("Bearer {VIEWER}");

    assert_eq!(
        gate.principal(
            Authorization::One(header.as_bytes()),
            Some(b"http://evil.example")
        ),
        Ok(Principal::listed("watch", Role::Viewer, Scope::Every))
    );
    assert_eq!(
        gate.principal(
            Authorization::One(b"Basic dev"),
            Some(b"http://localhost:5463")
        ),
        Err(NoPrincipal::CredentialRefused(Check::Form))
    );
}

/// A server on port 80 is its own origin with no port, as a browser writes it.
///
/// Scenario: a server in development mode on port 80 takes requests with no credential from `http://localhost` and from `http://localhost:80`.
///
/// Expected behavior:
/// - the first is `dev`; the second is foreign, as no browser writes it.
#[test]
fn port_80_is_written_as_a_browser_writes_it() {
    let gate = gate(OwnAddresses::local(80));

    assert_eq!(
        gate.principal(Authorization::Absent, Some(b"http://localhost")),
        Ok(Principal::development())
    );
    assert_eq!(
        gate.principal(Authorization::Absent, Some(b"http://localhost:80")),
        Err(NoPrincipal::ForeignOrigin)
    );
}
