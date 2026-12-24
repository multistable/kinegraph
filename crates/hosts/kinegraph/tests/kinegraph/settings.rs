// SPDX-License-Identifier: Apache-2.0
//! `serve` reads its settings first, and does not start on settings that do not pass (settings §4, principals §6): it says every refusal, and exits with its class (command line §4).

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use access::Role;
use serde_json::{Value, json};
use settings::{Given, Mode, Store};

use crate::running::{Running, sent};
use crate::shared::folder;
use crate::starting::migrated_in;

/// A server in production that keeps a SQLite store and lists the tests' credential, [`LISTED`], for `north`.
pub(crate) const PRODUCTION: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/kinegraph/production.toml"
);

/// The settings that the chart's `ConfigMap` writes with every value of `charts/kinegraph/ci/default-values.yaml` set, byte for byte, as the chart's check holds them.
const CHART: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kinegraph/chart.toml");

/// Settings with a key that no setting names and a credential whose role is none of the four.
const FAULTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kinegraph/faults.toml");

/// The tests' listed credential, whose SHA-256 [`PRODUCTION`] lists.
pub(crate) const LISTED: &str = "the-hosts-tests-listed-credential_0123456789";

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
/// Scenario: `serve` is given `--mode production`, a `sqlite` store by its variables, and no settings file.
///
/// Expected behavior:
/// - nothing on standard output, and exit 6, `invalid_input`;
/// - standard error is one line, the refusal of `mode` from the option, with the change that lists a credential.
#[test]
fn a_production_server_with_no_credential_does_not_start() {
    let store = [
        ("KINEGRAPH_STORE_KIND", "sqlite"),
        ("KINEGRAPH_STORE_DATA", "production.db"),
    ];

    let ran = served(&["--mode", "production", "--listen", "127.0.0.1:0"], &store);

    assert_eq!(String::from_utf8(ran.stdout).unwrap(), "");
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        "kinegraph: `mode` (option): List a credential in `access.credentials`: in production a server believes the credentials that its settings list and no other, so with none it would refuse every request.\n"
    );
    assert_eq!(ran.status.code(), Some(6));
}

/// Settings with several faults are refused with every one of them, each on a line of its own; a settings file that is not there is said with its path.
///
/// Scenario: `serve` is given a file with a key that no setting names and a credential with a role that is none of the four, `--listen` with no port, and `KINEGRAPH_ADDRESS` with a path; then a file that is not there.
///
/// Expected behavior:
/// - nothing on standard output each time;
/// - first, four lines on standard error, in the order of the file's keys and then of the settings: the key, `listen` from the option, `address` from the variable, and the credential, and exit 6, `invalid_input`;
/// - then one line, which names the file's path, and exit 3, `not_found`.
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
        (Some(6), Some(3))
    );
}

/// A server in production believes the credentials that its settings list, and no other: a request with no credential is `unauthenticated`, and one whose credential is not listed is refused at the check `listed`.
///
/// Scenario: a server is started on the settings file of a server in production that lists the tests' credential for `north`, over the store that `migrate` made, and `whoami` is asked with that credential, with none, and with another of the listed form.
///
/// Expected behavior:
/// - the first is answered with the listed principal and its role in `north`;
/// - the second is 401 `unauthenticated`, and the third 401 `credential_refused` at `listed`.
#[test]
fn a_production_server_believes_its_listed_credentials_alone() {
    let at = folder("believes");
    assert!(migrated_in(&at, &["--config", PRODUCTION]).status.success());
    let (_running, address) =
        Running::ready_in(&at, &["--config", PRODUCTION, "--listen", "127.0.0.1:0"]);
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

/// A settings file that is not read is said with its path, and the start exits with the class of why: a file that is not there, `not_found`, one that the system refuses to read, `refused`, and one that is not what a start takes, `invalid_input`. A relative path is read from the folder that the program was started in, and where that folder is gone, the file is not there, said with its path as it was written.
///
/// Scenario: `serve` is given a file whose second line gives a key no value, then a file that no one may read, which is let be read again once it has been tried; then a shell makes a folder, goes into it, removes it, and starts `serve --config settings.toml` there.
///
/// Expected behavior:
/// - nothing on standard output each time, and one line on standard error that names the file's path;
/// - exit 6, `invalid_input`, then 4, `refused`, then 3, `not_found`, with `settings.toml` as it was written.
#[test]
fn a_file_that_is_not_read_exits_with_its_class() {
    let folder =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("settings-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let not_toml = folder.join("not-toml.toml");
    std::fs::write(&not_toml, "mode = \"development\"\nlisten = \n").unwrap();
    let closed = folder.join("closed.toml");
    if closed.exists() {
        std::fs::remove_file(&closed).unwrap();
    }
    std::fs::write(&closed, "mode = \"development\"\n").unwrap();
    std::fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let gone = folder.join("gone");

    let unreadable = served(&["--config", not_toml.to_str().unwrap()], &[]);
    let refused = served(&["--config", closed.to_str().unwrap()], &[]);
    std::fs::set_permissions(&closed, Permissions::from_mode(0o600)).unwrap();
    let nothing = Command::new("sh")
        .args([
            "-c",
            r#"mkdir "$1" && cd "$1" && rmdir "$1" && exec "$2" serve --config settings.toml"#,
            "sh",
        ])
        .arg(&gone)
        .arg(env!("CARGO_BIN_EXE_kinegraph"))
        .env_clear()
        .output()
        .unwrap();

    for (ran, path, class) in [
        (unreadable, not_toml.to_str().unwrap(), 6),
        (refused, closed.to_str().unwrap(), 4),
        (nothing, "settings.toml", 3),
    ] {
        let errors = String::from_utf8(ran.stderr).unwrap();
        assert_eq!(ran.stdout.len(), 0, "{path}");
        assert_eq!(errors.lines().count(), 1, "{errors}");
        assert!(errors.contains(&format!("`{path}`")), "{errors}");
        assert_eq!(ran.status.code(), Some(class), "{errors}");
    }
}

/// The settings that the chart writes are read as the program reads its settings, and pass: a server in production that the chart starts does not refuse them.
///
/// Scenario: the settings file that the chart's `ConfigMap` writes with every value set is read through `settings::read`, with no option, no variable, and no folder that the program was started in. The program itself is not run: with these settings it would listen on `0.0.0.0:5463`.
///
/// Expected behavior:
/// - it is read, in production, listening on `0.0.0.0:5463`;
/// - the store is a SQLite file at `/data/kinegraph/store.db`;
/// - the one listed credential is `the-credential`, a viewer, and the text `the chart's test credential` is found as its principal.
#[test]
fn the_chart_s_settings_are_read_and_pass() {
    let given = Given {
        config: Some(Path::new(CHART)),
        options: &[],
        variables: &|_| None,
        folder: &|| None,
    };

    let read = settings::read(&given).unwrap();

    assert_eq!(read.mode(), Mode::Production);
    assert_eq!(read.listen().to_string(), "0.0.0.0:5463");
    assert_eq!(
        read.store(),
        &Store::Sqlite {
            data: PathBuf::from("/data/kinegraph/store.db")
        }
    );
    let listed: Vec<_> = (read.credentials().in_order().iter())
        .map(|credential| (credential.name.as_str(), credential.role))
        .collect();
    assert_eq!(listed, [("the-credential", Role::Viewer)]);
    let found = read.credentials().find("the chart's test credential");
    assert_eq!(
        found.map(|principal| principal.name().to_owned()),
        Some("listed:the-credential".to_owned())
    );
}
