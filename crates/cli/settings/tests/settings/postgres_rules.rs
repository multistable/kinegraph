// SPDX-License-Identifier: Apache-2.0
//! What is refused of a `postgres` store that rests on more than one setting, or on what a file is (settings §4, rules 2, 3 and 8): an address that turns the verification of its database off in production, a store with no address, a setting given for another kind of store, and a file that the server cannot read; that `migrate` reads a store of every kind and judges every other setting; and that a server takes none in Postgres. No database is reached.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use kinegraph_settings::{AnyStore, Encryption, Layer, Postgres, Store};

use crate::given::{
    CREDENTIAL, SQLITE, folder, in_development, named, refused, settings, store_in, written,
};
use crate::postgres::{POSTGRES, URL, by_variable, defaulted, postgres, read};

/// A `postgres` store with no `store.url` is refused, and so is one in production whose `store.url` turns the verification of its database off, each as the given setting that makes the rule apply (settings §4.2, §4.3).
///
/// Scenario: `postgres` is given by its variable alone, and then by a file in production that lists a credential; then a store whose `store.url` says `sslmode=disable` is given by its variables to a start in production, whose mode is given by the option, and to one whose `mode` is no mode.
///
/// Expected behavior:
/// - the first two are refused once, as `store.kind`, from the layer that gave it, with the change that gives `store.url`;
/// - the third is refused once, as `store.url` from the variable, with the change that leaves `sslmode=disable` out;
/// - the last is refused as `mode` alone: the rule is not judged over a mode that was not read.
#[test]
fn a_postgres_store_has_its_database_verified_in_production() {
    let unsaid = "Give `store.url`, the database of a `postgres` store: it has no default.";
    let unverified = "Leave `sslmode=disable` out of `store.url`, or run in `development`: in production the database's certificate and its name are verified.";
    let plain = format!("{URL}?sslmode=disable");
    let disabled = [POSTGRES[0], ("KINEGRAPH_STORE_URL", plain.as_str())];
    let kind = format!("mode = \"production\"\n[store]\nkind = \"postgres\"\n{CREDENTIAL}");
    let in_mode = |mode: &str| {
        store_in(
            &|| Some(folder()),
            Some(CREDENTIAL),
            &[("--mode", mode)],
            &disabled,
        )
    };

    let by_variable = read(None, &POSTGRES[..1]);
    let by_file = read(Some(&kind), &[]);
    let production = in_mode("production");
    let no_mode = in_mode("staging");

    assert_eq!(
        refused(by_variable),
        [("store.kind".to_owned(), Layer::Variable, unsaid.to_owned())]
    );
    assert_eq!(
        refused(by_file),
        [("store.kind".to_owned(), Layer::File, unsaid.to_owned())]
    );
    assert_eq!(
        refused(production),
        [(
            "store.url".to_owned(),
            Layer::Variable,
            unverified.to_owned()
        )]
    );
    assert_eq!(named(no_mode), [("mode".to_owned(), Layer::Option)]);
}

/// A setting of a store that is given for a kind that `store.kind` does not say is refused, each once, by its own name and layer, and judged for nothing else (settings §4.3).
///
/// Scenario: `migrate` is given a file with the six settings of a `postgres` store, its `ca` and its `password_file` naming files that are not there, and no `store.kind`, so that the store is in `sqlite`; then with `memory` by the variable of `store.kind`; then in production, with a credential and no `store.kind`; then `postgres` with a `store.data` that names a folder.
///
/// Expected behavior:
/// - the first and the second are refused six times, in the order of settings §2, each as its setting from the file, with the change that removes it and names the kind that the store is in;
/// - the third is refused once, as `mode`, since no kind is said;
/// - the fourth once, as `store.data`, with the change that removes it, and its path is not read.
#[test]
fn a_setting_given_for_a_store_of_another_kind_is_refused() {
    let store = format!(
        "[store]\nurl = \"{URL}\"\nca = \"missing.pem\"\npassword_file = \"missing\"\nschema = \"flows\"\npool = 2\ntimeout = 20\n"
    );
    let removed = |kept: &str| {
        ["url", "ca", "password_file", "schema", "pool", "timeout"].map(|key| {
            let name = format!("store.{key}");
            let change = format!(
                "Remove `{name}`, or set `store.kind` to `postgres`: `{name}` is of a `postgres` store, and this one is in `{kept}`."
            );
            (name, Layer::File, change)
        })
    };
    let a_folder = folder();

    let sqlite = read(Some(&store), &[]);
    let memory = read(Some(&store), &[("KINEGRAPH_STORE_KIND", "memory")]);
    let unsaid = store_in(
        &|| Some(folder()),
        Some(&format!("{store}{CREDENTIAL}")),
        &[("--mode", "production")],
        &[],
    );
    let filed = read(
        None,
        &[
            POSTGRES[0],
            POSTGRES[1],
            ("KINEGRAPH_STORE_DATA", a_folder.to_str().unwrap()),
        ],
    );

    assert_eq!(refused(sqlite), removed("sqlite"));
    assert_eq!(refused(memory), removed("memory"));
    assert_eq!(named(unsaid), [("mode".to_owned(), Layer::Option)]);
    assert_eq!(
        refused(filed),
        [(
            "store.data".to_owned(),
            Layer::Variable,
            "Remove `store.data`, or keep the store in `sqlite`: `store.data` is the file of a `sqlite` store, and this one is in `postgres`.".to_owned()
        )]
    );
}

/// A `store.ca` or a `store.password_file` that the server cannot read is refused, saying why and not repeating its path, whatever `store.url` says of the verification; what either holds is not judged (settings §4.8).
///
/// Scenario: a `postgres` store is given both, by their variables: two files that are not there; a folder and a file that no one may read, which is let be read again once it has been tried; two relative paths where the folder that the program was started in is gone; a `ca` that is not there beside `sslmode=disable`; then a `ca` that holds no certificate and an empty file of a password; and that `ca` beside `sslmode=disable`.
///
/// Expected behavior:
/// - each of the first four is refused for each file that it gives, in the order of settings §2, with the change that names a file and says why;
/// - the fifth is read, with both files;
/// - the last is read, and is not verified.
#[test]
fn a_file_of_a_postgres_store_that_cannot_be_read_is_refused() {
    let closed = folder().join(written(b"a password"));
    std::fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let said = std::fs::File::open(&closed).unwrap_err().to_string();
    let no_certificate = folder().join(written(b"no certificate"));
    let empty = folder().join(written(b""));
    let missing = [folder().join("missing.pem"), folder().join("missing")];
    let text = |path: &PathBuf| path.to_str().unwrap().to_owned();
    let disabled = format!("{URL}?sslmode=disable");
    let given = |url: &str, ca: &str, password: Option<&str>, here: Option<PathBuf>| {
        let mut variables = vec![
            POSTGRES[0],
            ("KINEGRAPH_STORE_URL", url),
            ("KINEGRAPH_STORE_CA", ca),
        ];
        variables.extend(password.map(|path| ("KINEGRAPH_STORE_PASSWORD_FILE", path)));
        store_in(&|| here.clone(), None, &[], &variables)
    };
    let here = Some(folder());

    let not_there = given(
        URL,
        &text(&missing[0]),
        Some(&text(&missing[1])),
        here.clone(),
    );
    let unread = given(URL, &text(&folder()), Some(&text(&closed)), here.clone());
    std::fs::set_permissions(&closed, Permissions::from_mode(0o600)).unwrap();
    let gone = given(URL, "ca.pem", Some("password"), None);
    let beside = given(&disabled, &text(&missing[0]), None, here.clone());
    let read = given(
        URL,
        &text(&no_certificate),
        Some(&text(&empty)),
        here.clone(),
    );
    let read_disabled = given(&disabled, &text(&no_certificate), None, here);

    let refusal = |name: &str, change: String| (name.to_owned(), Layer::Variable, change);
    let named = |name: &str, why: &str| {
        refusal(
            name,
            format!("Name in `{name}` a file that this server can read: {why}."),
        )
    };
    let relative = |name: &str| {
        refusal(
            name,
            format!(
                "Give `{name}` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone."
            ),
        )
    };
    assert_eq!(
        refused(not_there),
        [
            named("store.ca", "it is not there"),
            named("store.password_file", "it is not there"),
        ]
    );
    assert_eq!(
        refused(unread),
        [
            named("store.ca", "it is a folder"),
            named("store.password_file", &format!("it is not read: {said}")),
        ]
    );
    assert_eq!(
        refused(gone),
        [relative("store.ca"), relative("store.password_file")]
    );
    assert_eq!(refused(beside), [named("store.ca", "it is not there")]);
    assert_eq!(
        postgres(read),
        Postgres {
            encryption: Encryption::Verified {
                ca: Some(no_certificate)
            },
            password_file: Some(empty),
            ..defaulted()
        }
    );
    assert_eq!(postgres(read_disabled).encryption, Encryption::Disabled);
}

/// `migrate` reads a store in memory and one in a file as a server does, refuses a kind that is none of the three, and judges every other setting as a start does (versions §3).
///
/// Scenario: `migrate` is given `memory`; then nothing; then a `sqlite` store in production, with a credential; then a `store.kind` of `mysql`; then a `postgres` store with a `listen` that is no address, and with a file whose key names no setting.
///
/// Expected behavior:
/// - the first three are the stores that a start with the same settings has;
/// - the fourth is refused as `store.kind`, with the change that names the three kinds;
/// - the last is refused twice, as the key from the file and as `listen` from the option.
#[test]
fn migrate_reads_a_store_of_every_kind_and_judges_every_other_setting() {
    let production = [("--mode", "production")];
    let memory = [("KINEGRAPH_STORE_KIND", "memory")];
    let in_production = store_in(&|| Some(folder()), Some(CREDENTIAL), &production, &SQLITE);
    let other = read(None, &[("KINEGRAPH_STORE_KIND", "mysql")]);
    let faults = store_in(
        &|| Some(folder()),
        Some("held = 5"),
        &[("--listen", "5463")],
        &POSTGRES,
    );

    let started = [
        settings(None, &[], &memory),
        settings(None, &[], &[]),
        settings(Some(CREDENTIAL), &production, &SQLITE),
    ]
    .map(|read| AnyStore::Served(read.unwrap().store().clone()));
    assert_eq!(
        [read(None, &memory), read(None, &[]), in_production].map(Result::unwrap),
        started
    );
    assert_eq!(started[0], AnyStore::Served(Store::Memory));
    assert_eq!(
        refused(other),
        [by_variable(
            "store.kind",
            "KINEGRAPH_STORE_KIND",
            "`memory`, `sqlite` or `postgres`"
        )]
    );
    assert_eq!(
        named(faults),
        [
            ("held".to_owned(), Layer::File),
            ("listen".to_owned(), Layer::Option),
        ]
    );
}

/// `dev` refuses a `postgres` store in the words in which `serve` does: its kind as a value that `store.kind` does not take, and each of its settings as a key that names no setting.
///
/// Scenario: a file writes `[store]` with `kind = "postgres"` and each of the six settings of that kind; it is read as `serve` reads it, and as `dev` does; then `postgres` is given by its variable, with a `store.url` by its own, to each.
///
/// Expected behavior:
/// - `dev`'s refusals of the file are `serve`'s: seven, `store.kind` the last;
/// - its refusal of the variables is `serve`'s: `store.kind` alone, since a variable that names no setting of theirs is not read.
#[test]
fn dev_refuses_a_postgres_store_as_serve_does() {
    let text = format!(
        "[store]\nkind = \"postgres\"\nurl = \"{URL}\"\nca = \"ca.pem\"\npassword_file = \"password\"\nschema = \"flows\"\npool = 2\ntimeout = 20\n"
    );

    let file = refused(in_development(Some(&text), &[], &[]));
    let variables = refused(in_development(None, &[], &POSTGRES));

    assert_eq!(file, refused(settings(Some(&text), &[], &[])));
    assert_eq!(file.len(), 7);
    assert_eq!(file[6].0, "store.kind");
    assert_eq!(variables, refused(settings(None, &[], &POSTGRES)));
    assert_eq!(
        variables,
        [by_variable(
            "store.kind",
            "KINEGRAPH_STORE_KIND",
            "`memory` or `sqlite`"
        )]
    );
}
