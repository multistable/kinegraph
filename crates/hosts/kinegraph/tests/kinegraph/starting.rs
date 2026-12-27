// SPDX-License-Identifier: Apache-2.0
//! `serve` takes its store before it listens, as a server serves it as it starts (versions §3, its table): in development it makes and moves a store that is older or not there, and in production it makes and moves nothing; in either it serves a store at the server's version or the next, and refuses one newer than the next. A store that it does not serve is the line of its refusal, as `migrate`'s is, followed by the descriptions of `serve` and of the program, and the start exits with its class before it listens (command line §5, §8).
//!
//! The program has three moves, the one that makes releases' tables, the one that makes runs' and the one that makes the table of the store's runner, so its version is 3, and a store that is older is one at version 2, as a build of the two first moves made it, at version 1, as a build of releases' move alone made it, or at version 0. A start's runner, as it is written into its store, is held in `runners`. Each start is in a folder of its own, from which the settings' relative paths are read: development's default `.kinegraph/dev.db`, and production's `production.db` in [`PRODUCTION`] and [`EVERY`].

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use access::Space;
use at_once::at_once;
use kept_deployments::{Deployment, KeptDeployments as _};
use output::{ListenRefused, ListenWhy, ProgramRefusal, StoreRefused};
use releases_sqlite::{MAKE_TABLES, Tables};
use serde_json::{Value, json};
use settings::Store;

use crate::lines::{parts, said};
use crate::migrating::{version, written};
use crate::running::{DEVELOPMENT, PATIENCE, Running, sent};
use crate::settings::{LISTED, PRODUCTION};
use crate::shared::folder;

mod runners;

/// A server in production that keeps a SQLite store in `production.db` and lists the tests' credential, [`LISTED`], as an admin in every space.
const EVERY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/kinegraph/every.toml");

/// The words of a start on a port of `127.0.0.1` that the system chooses, in production, on [`PRODUCTION`].
pub(crate) const IN_PRODUCTION: [&str; 4] = ["--config", PRODUCTION, "--listen", "127.0.0.1:0"];

/// Runs `kinegraph migrate` followed by `words`, with no variable, in the folder `at`, and returns its two streams and its exit.
pub(crate) fn migrated_in(at: &Path, words: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("migrate")
        .args(words)
        .env_clear()
        .current_dir(at)
        .output()
        .unwrap()
}

/// Returns the file of development's store in the folder `at`.
pub(crate) fn development(at: &Path) -> PathBuf {
    at.join(".kinegraph").join("dev.db")
}

/// Returns the file of production's store in the folder `at`.
pub(crate) fn production(at: &Path) -> PathBuf {
    at.join("production.db")
}

/// Starts `kinegraph serve` followed by `words` in the folder `at`, once it says that it listens stops it by `SIGINT`, and returns whether it ended within the tests' patience: its connection to the store is closed then, so the store's file holds what it wrote.
pub(crate) fn served_and_stopped(at: &Path, words: &[&str]) -> bool {
    let (mut running, _address) = Running::ready_in(at, words);
    running.signal("INT");
    running.ended(PATIENCE).is_some()
}

/// Starts `kinegraph serve` followed by `words` in the folder `at`, where it is to end before it listens, and returns the parts of each line of its standard output that [`parts`] reads, its standard error and its exit.
pub(crate) fn refused_in(at: &Path, words: &[&str]) -> (Vec<Value>, String, Option<i32>) {
    let mut running = Running::start_in(at, words);
    let ended = running.ended(PATIENCE).unwrap();
    let (lines, errors) = running.rest();
    (
        lines.iter().map(|line| parts(line)).collect(),
        errors,
        ended.code(),
    )
}

/// Returns what a start that `refusal` ends before it listens writes: the line of the refusal alone, nothing on standard error, and exit 4, `refused`.
pub(crate) fn refusal(refusal: &ProgramRefusal) -> (Vec<Value>, String, Option<i32>) {
    said_of(refusal, 4)
}

/// Returns what a start that `refusal` ends before it listens writes: the line of the refusal alone, nothing on standard error, and the exit `exit`.
pub(crate) fn said_of(refusal: &ProgramRefusal, exit: i32) -> (Vec<Value>, String, Option<i32>) {
    (vec![said("serve", refusal)], String::new(), Some(exit))
}

/// Returns the refusal of a store at `store`, or at no version, by this program, at version 3.
const fn unserved(store: Option<u32>) -> ProgramRefusal {
    ProgramRefusal::StoreRefused(StoreRefused::Version {
        server_version: 3,
        store_version: store,
    })
}

/// Makes a store in a folder of the test `name`'s own by `migrate` followed by `settings`, writes its version as 4, starts `serve` followed by `words` over it and stops it once it listens; returns whether it ended within the tests' patience, and the version of the store in the file that `data` gives, then.
fn at_the_next(
    name: &str,
    settings: &[&str],
    words: &[&str],
    data: fn(&Path) -> PathBuf,
) -> (bool, i32) {
    let at = folder(&format!("starting-next-{name}"));
    assert!(migrated_in(&at, settings).status.success(), "{name}");
    written(&data(&at), 4);
    let stopped = served_and_stopped(&at, words);
    (stopped, version(&data(&at)))
}

/// A server in development makes its store where none is, at the server's version, and serves.
///
/// Scenario: `serve` is started in development in an empty folder, and stopped once it listens.
///
/// Expected behavior:
/// - it listens, and ends when it is stopped;
/// - the store's file is made, with the folder above it, at version 3.
#[test]
fn a_development_server_makes_its_store_where_none_is_and_serves() {
    let at = folder("starting-made");

    let stopped = served_and_stopped(&at, &DEVELOPMENT);

    assert!(stopped);
    assert_eq!(version(&development(&at)), 3);
}

/// A server in development moves a store that is older to the server's version, and serves.
///
/// Scenario: `serve` is started in development over an empty file, which SQLite reads as a database at version 0, and stopped once it listens.
///
/// Expected behavior:
/// - it listens, and ends when it is stopped;
/// - the store is at version 3.
#[test]
fn a_development_server_moves_an_older_store_and_serves() {
    let at = folder("starting-older");
    fs::create_dir_all(at.join(".kinegraph")).unwrap();
    fs::write(development(&at), b"").unwrap();

    let stopped = served_and_stopped(&at, &DEVELOPMENT);

    assert!(stopped);
    assert_eq!(version(&development(&at)), 3);
}

/// A server serves a store at the next version as it stands, in either mode, and moves nothing.
///
/// Scenario: in each mode, `migrate` makes the store, its version is written as 4, and `serve` is started over it and stopped once it listens.
///
/// Expected behavior:
/// - it listens each time, and ends when it is stopped;
/// - each store stays at version 4.
#[test]
fn a_server_in_either_mode_serves_a_store_at_the_next_version_and_moves_nothing() {
    let development = at_the_next("development", &[], &DEVELOPMENT, development);
    let production = at_the_next(
        "production",
        &["--config", PRODUCTION],
        &IN_PRODUCTION,
        production,
    );

    assert_eq!((development, production), ((true, 4), (true, 4)));
}

/// A server in production refuses a store that is missing, older or newer than the next, each as `version`, before it listens, and makes and moves nothing.
///
/// Scenario: `serve` is started in production in an empty folder; then over a store that `migrate` made, its version written as 2, the version that a build of the two first moves made; then as 5.
///
/// Expected behavior:
/// - nothing on standard error each time, and exit 4, `refused`;
/// - standard output is the line of the refusal `version` of a server at 3: with no store's version, then with 2, then with 5;
/// - no file is made where none was, and the store stays at 2, and at 5.
#[test]
fn a_production_server_refuses_a_store_that_is_missing_older_or_newer() {
    let missing = folder("starting-production-missing");
    let older = folder("starting-production-older");
    let newer = folder("starting-production-newer");
    for (at, store) in [(&older, 2), (&newer, 5)] {
        assert!(migrated_in(at, &["--config", PRODUCTION]).status.success());
        written(&production(at), store);
    }

    let refused = [
        refused_in(&missing, &IN_PRODUCTION),
        refused_in(&older, &IN_PRODUCTION),
        refused_in(&newer, &IN_PRODUCTION),
    ];

    assert_eq!(
        refused,
        [None, Some(2), Some(5)].map(|store| refusal(&unserved(store)))
    );
    assert!(!production(&missing).exists());
    assert_eq!(
        (version(&production(&older)), version(&production(&newer))),
        (2, 5)
    );
}

/// A server in development refuses a store newer than the next version as `version`, before it listens, and leaves it as it is.
///
/// Scenario: `migrate` makes development's store, its version is written as 5, and `serve` is started over it.
///
/// Expected behavior:
/// - the line of the refusal `version` of a server at 3 and a store at 5, nothing on standard error, and exit 4, `refused`;
/// - the store stays at 5.
#[test]
fn a_development_server_refuses_a_store_newer_than_the_next() {
    let at = folder("starting-development-newer");
    assert!(migrated_in(&at, &[]).status.success());
    written(&development(&at), 5);

    let refused = refused_in(&at, &DEVELOPMENT);

    assert_eq!(refused, refusal(&unserved(Some(5))));
    assert_eq!(version(&development(&at)), 5);
}

/// A store that is no store, or that the system does not let the server write, is refused before the server listens, by its reason.
///
/// Scenario: `serve` is started in development over a file that holds a line of text; then in production over a store that `migrate` made, which no one may write.
///
/// Expected behavior:
/// - nothing on standard error each time, and exit 4, `refused`;
/// - standard output is the line of `not_a_store` with the file's path, then of `not_admitted` with the file's path and no setting;
/// - the first file still holds its line.
#[test]
fn a_store_that_is_no_store_or_not_admitted_is_refused_before_listening() {
    let text = folder("starting-no-store");
    fs::create_dir_all(text.join(".kinegraph")).unwrap();
    fs::write(development(&text), "not a database\n").unwrap();
    let closed = folder("starting-not-admitted");
    assert!(
        migrated_in(&closed, &["--config", PRODUCTION])
            .status
            .success()
    );
    fs::set_permissions(production(&closed), Permissions::from_mode(0o444)).unwrap();
    let path = |data: PathBuf| data.display().to_string();

    let no_store = refused_in(&text, &DEVELOPMENT);
    let not_admitted = refused_in(&closed, &IN_PRODUCTION);

    fs::set_permissions(production(&closed), Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        no_store,
        refusal(&ProgramRefusal::StoreRefused(StoreRefused::NotAStore {
            path: path(development(&text)),
        }))
    );
    assert_eq!(
        not_admitted,
        refusal(&ProgramRefusal::StoreRefused(StoreRefused::NotAdmitted {
            path: path(production(&closed)),
            setting: None,
        }))
    );
    assert_eq!(
        fs::read_to_string(development(&text)).unwrap(),
        "not a database\n"
    );
}

/// `whoami` reads from the store the spaces in which something was deployed.
///
/// Scenario: releases' tables are made in production's store, at version 1, as a build of releases' move alone made it, and a deployment is kept there in `north`; `migrate` moves the store to the server's version, 3, with runs' tables and the table of the store's runner; a server in production that lists the tests' credential as an admin in every space is started over it, and asked `whoami` with that credential.
///
/// Expected behavior:
/// - it is answered with the listed principal, its role in `north`, and its role in every space.
#[test]
fn whoami_reads_the_deployed_spaces_from_the_store() {
    let at = folder("starting-deployed");
    let store = Store::Sqlite {
        data: production(&at),
    };
    let opened = store::migrate(&store, &[MAKE_TABLES], store::BUSY).unwrap();
    let tables = Tables::new(opened.connection);
    let north: Space = "north".parse().unwrap();
    let kept = at_once(tables.keep(
        &north,
        &Deployment {
            after: None,
            live: Vec::new(),
        },
    ))
    .unwrap();
    assert!(kept.is_ok());
    drop(tables);
    assert!(migrated_in(&at, &["--config", EVERY]).status.success());
    let (_running, address) =
        Running::ready_in(&at, &["--config", EVERY, "--listen", "127.0.0.1:0"]);

    let answer = sent(
        address,
        "POST /v1/access/whoami",
        &format!("authorization: Bearer {LISTED}\r\n"),
        b"",
    );

    assert_eq!(answer.status, 200);
    assert_eq!(
        serde_json::from_slice::<Value>(&answer.body).unwrap(),
        json!({"principal": "listed:ci", "spaces": [{"space": "north", "role": "admin"}], "every_space": "admin"})
    );
}

/// A server takes its store before it listens: where it cannot listen, a server in development has made and moved its store, and says `listen_refused`; one in production that refuses its store says that refusal, and not that it cannot listen (command line §8).
///
/// Scenario: a server listens on a port; a server in development in an empty folder is started on that port's address, then one in production in an empty folder, with no store, on the same address.
///
/// Expected behavior:
/// - nothing on standard error each time, and exit 4, `refused`;
/// - standard output is the line of the refusal `listen_refused` of the address with `in_use` in development, and of the refusal `version` of a server at 3 with no store's version in production;
/// - development's store is made, at version 3; no file is made in production.
#[test]
fn a_server_that_cannot_listen_has_taken_its_store_first() {
    let (_running, address) = Running::ready_given(&DEVELOPMENT);
    let listen = address.to_string();
    let made = folder("starting-unlistened-development");
    let missing = folder("starting-unlistened-production");

    let in_development = refused_in(&made, &["--listen", &listen]);
    let in_production = refused_in(&missing, &["--config", PRODUCTION, "--listen", &listen]);

    let unlistened = refusal(&ProgramRefusal::ListenRefused(ListenRefused {
        listen,
        why: ListenWhy::InUse,
    }));
    assert_eq!(in_development, unlistened);
    assert_eq!(in_production, refusal(&unserved(None)));
    assert_eq!(version(&development(&made)), 3);
    assert!(!production(&missing).exists());
}

/// An address that no interface of this machine has is refused as `listen_refused`, `not_assigned`, and the start exits 4 (command line §5).
///
/// Scenario: `serve` is started in production, over a store that `migrate` made, on `192.0.2.1:0`, an address of the block kept for documentation, which no machine is given; a server in development listens on a loopback address alone.
///
/// Expected behavior:
/// - the line of the refusal `listen_refused` of that address with `not_assigned`, nothing on standard error, and exit 4, `refused`.
#[test]
fn an_address_that_no_interface_has_is_refused_as_not_assigned() {
    let at = folder("starting-not-assigned");
    assert!(migrated_in(&at, &["--config", PRODUCTION]).status.success());

    let refused = refused_in(&at, &["--config", PRODUCTION, "--listen", "192.0.2.1:0"]);

    let not_assigned = refusal(&ProgramRefusal::ListenRefused(ListenRefused {
        listen: "192.0.2.1:0".to_owned(),
        why: ListenWhy::NotAssigned,
    }));
    assert_eq!(refused, not_assigned);
}
