// SPDX-License-Identifier: Apache-2.0
//! The first step: a request's credential, with the origin rule. A request with no good credential learns nothing, not even whether its address names a call (API §3).

use access::{Permission, Role};
use output::Reason;
use serde_json::json;

use crate::served::{
    Asked, For, OWN, PORT, address, as_dev, bearer, in_production, problem_of, signed,
};

/// Returns every address that the suites' server has a call at, and one at which it has none.
fn addresses() -> Vec<(&'static str, String)> {
    Permission::ALL
        .iter()
        .map(|&permission| ("POST", address(OWN, permission)))
        .chain([
            ("GET", "/metrics".to_owned()),
            ("POST", "/v1/access/whoami".to_owned()),
            ("POST", "/v1/spaces/north/runs/nothing".to_owned()),
            ("GET", "/nothing".to_owned()),
        ])
        .collect()
}

/// Returns a request of `method` to `path`.
fn asked(method: &str, path: &str) -> Asked {
    if method == "GET" {
        Asked::get(path)
    } else {
        Asked::post(path)
    }
}

/// In production, a request with no credential, or with one that fails a check, is refused at every address, a call's or not, with a challenge.
///
/// Scenario: a server in production mode is asked at the address of each of its calls, and at two that name no call: with no credential, with a credential that it does not list, with a header of another scheme, and with two `Authorization` headers.
///
/// Expected behavior:
/// - each is `unauthenticated`, `credential_refused` by `listed`, by `form` and by `form`, with `WWW-Authenticate: Bearer`, the same reply at every address.
#[test]
fn production_refuses_a_request_without_a_good_credential_everywhere() {
    let unlisted = format!("Bearer {}", "u".repeat(43));
    let refusals = [
        (None, Reason::Unauthenticated, json!({})),
        (
            Some(unlisted.as_str()),
            Reason::CredentialRefused,
            json!({"check": "listed"}),
        ),
        (
            Some("Basic dXNlcjpwYXNz"),
            Reason::CredentialRefused,
            json!({"check": "form"}),
        ),
    ];

    for (method, path) in addresses() {
        for (header, reason, details) in &refusals {
            let request = asked(method, path.as_str());
            let request = match header {
                Some(header) => request.with("authorization", header),
                None => request,
            };
            let replied = in_production(&request).unwrap();

            assert_eq!(problem_of(&replied), Some(*reason), "{method} {path}");
            assert_eq!(&replied.json()["details"], details);
        }

        let twice = asked(method, &path)
            .with("authorization", &bearer(Role::Admin, For::Every))
            .with("authorization", &bearer(Role::Admin, For::Every));
        let replied = in_production(&twice).unwrap();
        assert_eq!(replied.json()["details"], json!({"check": "form"}));
    }
}

/// A credential that an identity provider signed is judged by what that one's keys say, at every address alike, a call's or not: a request waits for them and learns nothing else of its call.
///
/// Scenario: a server in production mode is asked at the address of each of its calls, and at two that name no call, with the admin's credential for every space of an identity provider: where its key is not held, where the key does not prove it, and where the keys cannot be read.
///
/// Expected behavior:
/// - the first two are `credential_refused` by `key` and by `signature`, with a challenge;
/// - the last is `keys_unavailable`, with no detail and no challenge.
#[test]
fn a_signed_credential_is_refused_by_what_its_keys_say_everywhere() {
    for (method, path) in addresses() {
        for (signature, reason, details) in [
            ("no key", Reason::CredentialRefused, json!({"check": "key"})),
            (
                "another",
                Reason::CredentialRefused,
                json!({"check": "signature"}),
            ),
            ("unread", Reason::KeysUnavailable, json!({})),
        ] {
            let credential = signed(Role::Admin, For::Every, signature);
            let replied =
                in_production(&asked(method, &path).with("authorization", &credential)).unwrap();

            assert_eq!(problem_of(&replied), Some(reason), "{method} {path}");
            assert_eq!(replied.json()["details"], details);
        }
    }
}

/// In development, a request with no credential is the development identity, from no page or from the server's own, and every call is its; from a page of another origin it is `foreign_origin` at every address, a call's or not.
///
/// Scenario: a server in development mode on port 5463 is asked each planted call in `north` with no credential: with no `Origin`, from `http://localhost:5463`, and from `http://localhost:8080`; then every address from `https://elsewhere.example`.
///
/// Expected behavior:
/// - the first two pass each call as `dev`;
/// - every request from another origin is `foreign_origin`, with no challenge.
#[test]
fn development_gives_dev_from_the_servers_own_origin_alone() {
    let own = format!("http://localhost:{PORT}");
    for permission in Permission::ALL {
        let request = Asked::post(&address(OWN, permission));
        for replied in [
            as_dev(&request).unwrap(),
            as_dev(&request.clone().with("origin", &own)).unwrap(),
        ] {
            assert_eq!(replied.json()["principal"], json!("dev"));
        }
        let foreign = as_dev(&request.with("origin", "http://localhost:8080")).unwrap();
        assert_eq!(problem_of(&foreign), Some(Reason::ForeignOrigin));
    }

    for (method, path) in addresses() {
        let replied =
            as_dev(&asked(method, &path).with("origin", "https://elsewhere.example")).unwrap();
        assert_eq!(
            problem_of(&replied),
            Some(Reason::ForeignOrigin),
            "{method} {path}"
        );
    }
}

/// In development, a request that presents a credential is judged by it, from any origin, and one that fails a check is refused and never becomes `dev`.
///
/// Scenario: a server in development mode is asked to deploy in `north` with the viewer's credential for `north` from a foreign origin, and with a header of another scheme from its own.
///
/// Expected behavior:
/// - the first is `forbidden` deploy for a viewer: its credential, not the origin, decided;
/// - the second is `credential_refused` by `form`.
#[test]
fn development_judges_a_credential_and_never_turns_it_into_dev() {
    let deploy = Asked::post(&address(OWN, Permission::Deploy));

    let viewer = as_dev(
        &deploy
            .clone()
            .with("authorization", &bearer(Role::Viewer, For::Own))
            .with("origin", "https://elsewhere.example"),
    )
    .unwrap();
    assert_eq!(
        viewer.json()["details"],
        json!({"permission": "deploy", "role": "viewer"})
    );

    let other = as_dev(
        &deploy
            .with("authorization", "Basic dev")
            .with("origin", &format!("http://127.0.0.1:{PORT}")),
    )
    .unwrap();
    assert_eq!(problem_of(&other), Some(Reason::CredentialRefused));
}
