// SPDX-License-Identifier: Apache-2.0
//! `serve` reads its settings first, and does not start on settings that do not pass (settings §4, principals §6): it says every refusal, and exits 2.

use std::process::{Command, Output};

use serde_json::{Value, json};

use crate::running::{Running, sent};

/// A server in production that lists the tests' credential, [`LISTED`], for `north`.
const PRODUCTION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/kinegraph/production.toml"
);

/// Settings with a key that no setting names and a credential whose role is none of the four.
const FAULTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kinegraph/faults.toml");

/// The tests' listed credential, whose SHA-256 [`PRODUCTION`] lists.
const LISTED: &str = "the-hosts-tests-listed-credential_0123456789";

/// Runs `kinegraph serve` followed by `words`, with the variables `variables` alone, and returns its two streams and its exit.
fn served(words: &[&str], variables: &[(&str, &str)]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("serve")
        .args(words)
        .env_clear()
        .envs(variables.iter().copied())
        .output()
        .unwrap()
}

/// A server in production that lists no credential does not start: it would believe no one.
///
/// Scenario: `serve` is given `--mode production` and no settings file.
///
/// Expected behavior:
/// - nothing on standard output, and exit 2;
/// - standard error is one line, the refusal of `mode` from the option, with the change that lists a credential.
#[test]
fn a_production_server_with_no_credential_does_not_start() {
    let ran = served(&["--mode", "production", "--listen", "127.0.0.1:0"], &[]);

    assert_eq!(String::from_utf8(ran.stdout).unwrap(), "");
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        "kinegraph: `mode` (option): List a credential in `access.credentials`: in production a server believes the credentials that its settings list and no other, so with none it would refuse every request.\n"
    );
    assert_eq!(ran.status.code(), Some(2));
}

/// Settings with several faults are refused with every one of them, each on a line of its own; a settings file that is not there is said with its path.
///
/// Scenario: `serve` is given a file with a key that no setting names and a credential with a role that is none of the four, `--listen` with no port, and `KINEGRAPH_ADDRESS` with a path; then a file that is not there.
///
/// Expected behavior:
/// - nothing on standard output, and exit 2, each time;
/// - first, four lines on standard error, in the order of the file's keys and then of the settings: the key, `listen` from the option, `address` from the variable, and the credential;
/// - then one line, which names the file's path.
#[test]
fn settings_with_several_faults_are_refused_with_every_one() {
    let address = [("KINEGRAPH_ADDRESS", "https://kinegraph.example.com/")];
    let missing = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kinegraph/missing.toml");

    let faults = served(&["--config", FAULTS, "--listen", "127.0.0.1"], &address);
    let nothing = served(&["--config", missing], &[]);

    let errors = String::from_utf8(faults.stderr).unwrap();
    let refused: Vec<_> = (errors.lines())
        .map(|line| line.split(": ").take(2).collect::<Vec<_>>().join(": "))
        .collect();
    assert_eq!(
        refused,
        [
            "kinegraph: `moed` (file)",
            "kinegraph: `listen` (option)",
            "kinegraph: `address` (variable)",
            "kinegraph: `access.credentials` (file)",
        ]
    );
    assert_eq!(
        String::from_utf8(nothing.stderr).unwrap(),
        format!("kinegraph: no file is at `{missing}`\n")
    );
    assert_eq!((faults.stdout.len(), nothing.stdout.len()), (0, 0));
    assert_eq!(
        (faults.status.code(), nothing.status.code()),
        (Some(2), Some(2))
    );
}

/// A server in production believes the credentials that its settings list, and no other: a request with no credential is `unauthenticated`, and one whose credential is not listed is refused at the check `listed`.
///
/// Scenario: a server is started on the settings file of a server in production that lists the tests' credential for `north`, and `whoami` is asked with that credential, with none, and with another of the listed form.
///
/// Expected behavior:
/// - the first is answered with the listed principal and its role in `north`;
/// - the second is 401 `unauthenticated`, and the third 401 `credential_refused` at `listed`.
#[test]
fn a_production_server_believes_its_listed_credentials_alone() {
    let (_running, address) =
        Running::ready_given(&["--config", PRODUCTION, "--listen", "127.0.0.1:0"]);
    let whoami = |headers: &str| sent(address, "POST /v1/access/whoami", headers, b"");
    let bearer = |credential: &str| format!("authorization: Bearer {credential}\r\n");

    let listed = whoami(&bearer(LISTED));
    let none = whoami("");
    let other = whoami(&bearer(&LISTED.replace('0', "1")));

    assert_eq!(listed.status, 200);
    assert_eq!(
        serde_json::from_slice::<Value>(&listed.body).unwrap(),
        json!({"principal": "listed:ci", "spaces": [{"space": "north", "role": "operator"}]})
    );
    assert_eq!(
        (none.status, none.reason()),
        (401, "unauthenticated".to_owned())
    );
    assert_eq!(
        (other.status, other.reason()),
        (401, "credential_refused".to_owned())
    );
    let problem: Value = serde_json::from_slice(&other.body).unwrap();
    assert_eq!(problem["details"]["check"], "listed");
}
