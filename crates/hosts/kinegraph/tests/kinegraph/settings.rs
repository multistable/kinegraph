// SPDX-License-Identifier: Apache-2.0
//! `serve` reads its settings first, and does not start on settings that do not pass (settings §4, principals §6): its line is the refusal, with every setting that does not pass, and it exits with its class (command line §4, §5).

pub(crate) mod trusting;

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use access::Role;
use principals::{ClaimValue, Required};
use runs::{ServerTemporal, TemporalTls};
use serde_json::{Number, Value, json};
use settings::{AnyStore, Given, Mode, Runner, Store};

use crate::lines::line;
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

/// Settings that name the Temporal runner and where Temporal is reached, and nothing else.
const TEMPORAL: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kinegraph/temporal.toml");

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

/// A server in production that lists no credential and names no identity provider does not start: it would believe no one.
///
/// Scenario: `serve` is given `--mode production`, a `sqlite` store by its variables, and no settings file.
///
/// Expected behavior:
/// - nothing on standard error, and exit 6, `invalid_input`;
/// - standard output is the line of `settings_refused`, of one setting, `mode` from the option, with the change that gives it whom to believe.
#[test]
fn a_production_server_with_no_credential_does_not_start() {
    let store = [
        ("KINEGRAPH_STORE_KIND", "sqlite"),
        ("KINEGRAPH_STORE_DATA", "production.db"),
    ];

    let ran = served(&["--mode", "production", "--listen", "127.0.0.1:0"], &store);

    assert_eq!(
        (&line(&ran)["reason"], &line(&ran)["details"]),
        (
            &json!("settings_refused"),
            &json!({"count": 1, "settings": [{
                "setting": "mode",
                "layer": "option",
                "change": "List a credential in `access.credentials`, or name an identity provider in `access.identity_providers`: in production a server believes the credentials that its settings name and no other, so with none it would refuse every request.",
            }]})
        )
    );
    assert_eq!(ran.status.code(), Some(6));
}

/// `migrate` takes settings that name the Temporal runner, since it serves no run: it makes the store that they name.
///
/// Scenario: `migrate` is run in a folder of its own with [`TEMPORAL`], and no other setting.
///
/// Expected behavior:
/// - it succeeds, with nothing on standard error;
/// - the folder holds development's store, `.kinegraph/dev.db`.
#[test]
fn migrate_takes_the_temporal_runner() {
    let at = folder("temporal-runner-migrated");

    let ran = migrated_in(&at, &["--config", TEMPORAL]);

    assert_eq!(String::from_utf8_lossy(&ran.stderr), "");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stdout)
    );
    assert!(at.join(".kinegraph").join("dev.db").is_file());
}

/// Settings with several faults are refused with every one of them, in one line; a settings file that is not there is refused with its path.
///
/// Scenario: `serve` is given a file with a key that no setting names and a credential with a role that is none of the four, `--listen` with no port, and `KINEGRAPH_ADDRESS` with a path; then a file that is not there.
///
/// Expected behavior:
/// - nothing on standard error each time, and one line on standard output, followed by the descriptions of `serve` and of the program;
/// - first, `settings_refused` of four settings, in the order of the file's keys and then of the settings: the key, `listen` from the option, `address` from the variable, and the credential, and exit 6, `invalid_input`;
/// - then `no_file`, with the file's path, and exit 3, `not_found`.
#[test]
fn settings_with_several_faults_are_refused_with_every_one() {
    let address = [("KINEGRAPH_ADDRESS", "https://kinegraph.example.com/")];
    let missing = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kinegraph/missing.toml");

    let faults = served(&["--config", FAULTS, "--listen", "127.0.0.1"], &address);
    let nothing = served(&["--config", missing], &[]);

    let refused = line(&faults);
    let settings: Vec<_> = (refused["details"]["settings"].as_array().unwrap().iter())
        .map(|setting| format!("{} ({})", setting["setting"], setting["layer"]))
        .collect();
    assert_eq!(
        (&refused["reason"], &refused["details"]["count"]),
        (&json!("settings_refused"), &json!(4))
    );
    assert_eq!(
        settings,
        [
            r#""moed" ("file")"#,
            r#""listen" ("option")"#,
            r#""address" ("variable")"#,
            r#""access.credentials" ("file")"#,
        ]
    );
    assert_eq!(
        (&line(&nothing)["reason"], &line(&nothing)["details"]),
        (&json!("no_file"), &json!({"path": missing}))
    );
    assert_eq!(
        refused["next"],
        json!(["kinegraph describe serve", "kinegraph describe"])
    );
    assert_eq!(
        (faults.status.code(), nothing.status.code()),
        (Some(6), Some(3))
    );
}

/// A server in production whose settings name no identity provider believes the credentials that they list, and no other: a request with no credential is `unauthenticated`, and one whose credential is not listed is refused at the check `listed`.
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

/// A settings file that is not read is the line of why, with its path, and the start exits with its class: a file that is not there, `no_file`, `not_found`; one that the system refuses to read, `read_refused`, `refused`; and one that is not what a start takes, `file_unreadable`, `invalid_input`, with the place where it stops being TOML and nothing of what the reader of TOML says. A relative path is read from the folder that the program was started in, and where that folder is gone, the file is not there, said with its path as it was written.
///
/// Scenario: `serve` is given a file whose second line gives a key no value, then a file that no one may read, which is let be read again once it has been tried; then a shell makes a folder, goes into it, removes it, and starts `serve --config settings.toml` there.
///
/// Expected behavior:
/// - nothing on standard error each time, and one line on standard output, whose details name the file's path;
/// - `file_unreadable` with `not_toml` at line 2, column 10, and exit 6, `invalid_input`; then `read_refused` with what the system said, and 4, `refused`; then `no_file`, and 3, `not_found`, with `settings.toml` as it was written.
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

    let said = [&unreadable, &refused, &nothing].map(line);
    assert_eq!(
        said.each_ref().map(|said| said["reason"].clone()),
        ["file_unreadable", "read_refused", "no_file"].map(Value::from)
    );
    assert_eq!(
        said[0]["details"],
        json!({"why": "not_toml", "path": not_toml, "line": 2, "column": 10})
    );
    assert_eq!(said[1]["details"]["path"], json!(closed));
    assert!(
        said[1]["details"]["why"]
            .as_str()
            .is_some_and(|why| !why.is_empty())
    );
    assert_eq!(said[2]["details"], json!({"path": "settings.toml"}));
    assert_eq!(
        [unreadable, refused, nothing].map(|ran| ran.status.code()),
        [Some(6), Some(4), Some(3)]
    );
}

/// The settings that the chart writes are read as the program reads its settings, and pass: a server in production that the chart starts does not refuse them.
///
/// Scenario: the settings file that the chart's `ConfigMap` writes with every value set is read through `settings::read`, with no option, no variable, and no folder that the program was started in. The pod mounts a Secret at `/etc/kinegraph/secrets/the-secret`, and this machine has no such folder, so a copy of the file is read, in which a folder of the test's own, with the Secret's file in it, stands for `/etc/kinegraph/secrets`. The program itself is not run: with these settings it would listen on `0.0.0.0:5463`.
///
/// Expected behavior:
/// - it is read, in production, listening on `0.0.0.0:5463`;
/// - the store is a SQLite file at `/data/kinegraph/store.db`;
/// - the runner is Temporal's, at `temporal.example:7233`, in its namespace `the-namespace`, over TLS with the API key of the Secret's file, and with the queue of the namespace `shop`;
/// - the one identity provider has the prefix `the-prefix`, and a credential of its own must have the claims `share`, of 0.5, and `tier`, of the whole number 8;
/// - the one listed credential is `the-credential`, a viewer, and the text `the chart's test credential` is found as its principal.
#[test]
fn the_chart_s_settings_are_read_and_pass() {
    let secrets = folder("the-chart-s-secrets");
    let key = secrets.join("the-secret").join("the-key");
    std::fs::create_dir(key.parent().unwrap()).unwrap();
    std::fs::write(&key, "").unwrap();
    let written = std::fs::read_to_string(CHART).unwrap();
    let here = written.replace("/etc/kinegraph/secrets", secrets.to_str().unwrap());
    assert_ne!(here, written);
    let config = secrets.join("settings.toml");
    std::fs::write(&config, here).unwrap();
    let given = Given {
        config: Some(&config),
        options: &[],
        variables: &|_| None,
        folder: &|| None,
    };

    let read = settings::read(&given).unwrap();

    assert_eq!(read.mode(), Mode::Production);
    assert_eq!(read.listen().to_string(), "0.0.0.0:5463");
    assert_eq!(
        read.store(),
        &AnyStore::Sqlite(Store::Sqlite {
            data: PathBuf::from("/data/kinegraph/store.db")
        })
    );
    let temporal = ServerTemporal {
        address: "temporal.example:7233".to_owned(),
        namespace: "the-namespace".to_owned(),
        tls: Some(TemporalTls {
            ca: None,
            api_key_file: Some(key),
        }),
        queue: "kinegraph".to_owned(),
        queues: [("shop".to_owned(), "the-queue-{space}".to_owned())].into(),
    };
    assert_eq!(read.runner(), &Runner::Temporal(temporal));
    let required = [
        ("share", Number::from_f64(0.5).unwrap()),
        ("tier", 8.into()),
    ]
    .map(|(claim, number)| Required {
        claim: claim.to_owned(),
        value: ClaimValue::Number(number),
    });
    let trusted: Vec<_> = (read.identity_providers().in_order().iter())
        .map(|provider| (provider.prefix.as_str(), provider.required.as_slice()))
        .collect();
    assert_eq!(trusted, [("the-prefix", required.as_slice())]);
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
