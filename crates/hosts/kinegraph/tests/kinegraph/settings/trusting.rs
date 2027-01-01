// SPDX-License-Identifier: Apache-2.0
//! A server that the built program runs and that trusts an identity provider of the test's own: a credential that it signed is believed, one that it did not is refused, and that its keys cannot be read is said in the log once (principals §2.1).
//!
//! The identity provider's key is made as a test runs, and no file holds it; its keys are given by a server on `127.0.0.1`, where a server in production takes an address with no TLS too, since it is this machine (principals §6.3).

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::json;

use super::LISTED;
use crate::giving::{Giving, reply};
use crate::running::{Answer, PATIENCE, Running, sent};
use crate::shared::folder;
use crate::signing::Signing;
use crate::starting::migrated_in;

/// The settings of a server in production that keeps a SQLite store in `production.db`, and names no credential and no identity provider.
const PRODUCTION: &str =
    "mode = \"production\"\n\n[store]\nkind = \"sqlite\"\ndata = \"production.db\"\n";

/// An identity provider of a test's own, whose credentials give the role of their claim `role` in the space of their claim `space`.
pub(crate) struct Trusted {
    /// Its key.
    key: Signing,
    /// The server of its keys.
    giving: Giving,
}

impl Trusted {
    /// Returns an identity provider whose keys are given where they are asked.
    pub(crate) fn new() -> Self {
        let key = Signing::new();
        let keys = json!({"keys": [key.public("first")]}).to_string();
        Self::replying(key, reply("200 OK", &[], &keys))
    }

    /// Returns an identity provider of the key `key` whose server gives `reply` where its keys are asked.
    fn replying(key: Signing, reply: Vec<u8>) -> Self {
        let giving = Giving::replying(move |_| reply.clone());
        Self { key, giving }
    }

    /// Returns its table, as a settings file writes it.
    pub(crate) fn table(&self) -> String {
        let keys = format!("http://{}/keys", self.giving.address());
        let gives = ["viewer", "operator", "worker"]
            .map(|role| format!("{{ value = \"{role}\", role = \"{role}\" }}"))
            .join(", ");
        format!(
            r#"
[[access.identity_providers]]
issuer = "https://id.example.com"
keys = "{keys}"
audience = "kinegraph"
prefix = "ci"
space = {{ claim = "space" }}
role = {{ claim = "role", gives = [{gives}] }}
"#
        )
    }

    /// Returns a credential that `key` signed as the identity provider's own, which gives `role` in `space` for five minutes.
    #[expect(
        clippy::disallowed_methods,
        reason = "the program reads the system's time, and a credential of the test's is good at that time"
    )]
    fn signed_by(key: &Signing, role: &str, space: &str) -> String {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let claims = json!({
            "iss": "https://id.example.com",
            "aud": "kinegraph",
            "sub": "deploy",
            "exp": now.as_secs() + 300,
            "iat": now.as_secs(),
            "space": space,
            "role": role,
        });
        let header = json!({"alg": "ES256", "kid": "first"});
        let [header, claims] =
            [header, claims].map(|part| URL_SAFE_NO_PAD.encode(part.to_string()));
        let bytes = format!("{header}.{claims}");
        let signature = URL_SAFE_NO_PAD.encode(key.sign(bytes.as_bytes()));
        format!("{bytes}.{signature}")
    }

    /// Returns a credential of its own, which gives `role` in `space` for five minutes.
    pub(crate) fn credential(&self, role: &str, space: &str) -> String {
        Self::signed_by(&self.key, role, space)
    }
}

/// Returns a server of the settings `settings`, over a store that `migrate` made, in the folder `at`, and what answers its `whoami` to a caller that presents a credential.
fn serving(at: &Path, settings: &str) -> (Running, impl Fn(&str) -> Answer + use<>) {
    let file = at.join("trusting.toml");
    std::fs::write(&file, settings).unwrap();
    let file = file.display().to_string();
    assert!(migrated_in(at, &["--config", &file]).status.success());
    let (running, address) = Running::ready_in(at, &["--config", &file, "--listen", "127.0.0.1:0"]);
    let whoami = move |credential: &str| {
        let header = format!("authorization: Bearer {credential}\r\n");
        sent(address, "POST /v1/access/whoami", &header, b"")
    };
    (running, whoami)
}

/// A server in production that lists no credential and names an identity provider starts, and believes the credentials that it signed, and no other.
///
/// Scenario: a server in production is started on settings that name an identity provider alone; `whoami` is asked twice with a credential that its key signed, for an operator in `north`; and with one that another key signed by the same `kid`.
///
/// Expected behavior:
/// - the first two are 200, with the principal `ci:deploy` and its role in `north`, and the keys were asked for once;
/// - the last is 401 `credential_refused` at `signature`.
#[test]
fn a_production_server_believes_what_its_identity_provider_signed_alone() {
    let trusted = Trusted::new();
    let settings = format!("{PRODUCTION}{}", trusted.table());
    let (_running, whoami) = serving(&folder("trusting"), &settings);
    let credential = trusted.credential("operator", "north");

    for _ in 0..2 {
        let signed = whoami(&credential);

        assert_eq!(
            (signed.status, signed.json()),
            (
                200,
                json!({"principal": "ci:deploy", "spaces": [{"space": "north", "role": "operator"}]})
            )
        );
    }
    assert_eq!(trusted.giving.asked().len(), 1);
    let other = whoami(&Trusted::signed_by(&Signing::new(), "operator", "north"));
    assert_eq!(
        (other.status, other.reason(), &other.json()["details"]),
        (
            401,
            "credential_refused".to_owned(),
            &json!({"check": "signature"})
        )
    );
}

/// Where an identity provider's keys cannot be read, its credentials are `keys_unavailable`, the listed ones are believed, and the log says it once, by the identity provider's prefix and nothing of a credential.
///
/// Scenario: a server in production lists a credential and names an identity provider whose server answers with status 503; `whoami` is asked three times with a credential that its key signed, then with the listed one; and the server is stopped.
///
/// Expected behavior:
/// - the three are 503 `keys_unavailable`, and the listed one is 200;
/// - standard error holds one line, a warning that names `ci` and why, and no part of the credential.
#[test]
fn keys_that_cannot_be_read_are_said_once_in_the_log() {
    let trusted = Trusted::replying(Signing::new(), reply("503 Service Unavailable", &[], ""));
    let settings = format!("{}{}", include_str!("../production.toml"), trusted.table());
    let (mut running, whoami) = serving(&folder("trusting-unread"), &settings);
    let credential = trusted.credential("operator", "north");

    for _ in 0..3 {
        let signed = whoami(&credential);

        assert_eq!(
            (signed.status, signed.reason()),
            (503, "keys_unavailable".to_owned())
        );
    }
    assert_eq!(whoami(LISTED).status, 200);
    running.signal("TERM");
    assert!(running.ended(PATIENCE).is_some());
    let (_, log) = running.rest();

    let lines: Vec<&str> = log.lines().collect();
    let said = "the keys of the identity provider `ci` cannot be read: the reply has status 503, and not 200";
    assert_eq!(lines.len(), 1, "{log}");
    assert!(lines[0].contains(said), "{log}");
    assert!(
        credential.split('.').all(|part| !log.contains(part)),
        "{log}"
    );
}
