// SPDX-License-Identifier: Apache-2.0
//! What is refused of a `postgres` store that rests on more than one setting, or on what a file is (settings §4, rules 2, 3 and 8): an address that turns the verification of its database off in production, a store with no address, a setting given for another kind of store, and a file that the server cannot read; that every other setting is judged beside a store of any kind; and that `dev` takes one in Postgres as `serve` does. No database is reached.

use std::fs::Permissions;
use std::num::NonZeroUsize;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;
use std::time::Duration;

use kinegraph_settings::{Encryption, Layer, Postgres};

use crate::given::{
    CREDENTIAL, folder, in_development, named, read_in, refused, settings, written,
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
    let in_mode = |mode: &str| settings(Some(CREDENTIAL), &[("--mode", mode)], &disabled);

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
/// Scenario: a start is given a file with the six settings of a `postgres` store, its `ca` and its `password_file` naming files that are not there, and no `store.kind`, so that the store is in `sqlite`; then with `memory` by the variable of `store.kind`; then in production, with a credential and no `store.kind`; then `postgres` with a `store.data` that names a folder.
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
    let unsaid = settings(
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
        read_in(&|| here.clone(), None, &[], &variables)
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

/// `store.kind` takes the three kinds of the page and no other, and every other setting is judged beside a store of any of them, as `migrate`, which moves the store alone, needs too (versions §3).
///
/// Scenario: a start is given a `store.kind` of `mysql`, by its variable, then by the file, and then by its variable in production, with a file that lists a credential; then a `postgres` store with a `listen` that is no address, and with a file whose key names no setting.
///
/// Expected behavior:
/// - the first three are each refused once, as `store.kind`, with the change that names the three kinds: production's rule of the store, which rests on `store.kind`, is not judged where that is refused, so nothing is refused of `mode`;
/// - the last is refused twice, as the key from the file and as `listen` from the option.
#[test]
fn a_store_kind_is_one_of_three_and_every_other_setting_is_judged_beside_it() {
    let kinds = "`memory`, `sqlite` or `postgres`";

    let mysql = [("KINEGRAPH_STORE_KIND", "mysql")];
    let variable = read(None, &mysql);
    let file = read(Some("[store]\nkind = \"mysql\""), &[]);
    let production = settings(Some(CREDENTIAL), &[("--mode", "production")], &mysql);
    let faults = settings(Some("held = 5"), &[("--listen", "5463")], &POSTGRES);

    let by_kind = [by_variable("store.kind", "KINEGRAPH_STORE_KIND", kinds)];
    assert_eq!(refused(variable), by_kind);
    assert_eq!(refused(production), by_kind);
    assert_eq!(
        refused(file),
        [(
            "store.kind".to_owned(),
            Layer::File,
            format!("Write `store.kind` in the file as {kinds}.")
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

/// `dev` takes a `postgres` store as `serve` does, the default of `store.data` in the project's folder refusing nothing by being there; and since it serves in development alone, a `mode` of `production` is all that it refuses of a store whose database is not verified.
///
/// Scenario: a file writes `[store]` with `kind = "postgres"` and each of the six settings of that kind, its two files there; it is read as `serve` reads it, and as `dev` does; then `postgres` is given by its variable, with a `store.url` by its own, to `dev`; then with a `store.data` beside them, to each; then a file in production, with a credential, gives `dev` a `store.url` that says `sslmode=disable`.
///
/// Expected behavior:
/// - the file gives `dev` the store that it gives `serve`, with each of its settings;
/// - the variables give `dev` the store in that database with the page's defaults;
/// - the `store.data` is refused of `dev` as of `serve`, once;
/// - the last is refused once, as `mode`.
#[test]
fn dev_takes_a_postgres_store_as_serve_does() {
    let ca = folder().join(written(b"a certificate"));
    let password = folder().join(written(b"a word"));
    let text = format!(
        "[store]\nkind = \"postgres\"\nurl = \"{URL}\"\nca = \"{}\"\npassword_file = \"{}\"\nschema = \"flows\"\npool = 2\ntimeout = 20\n",
        ca.display(),
        password.display()
    );
    let filed = [
        POSTGRES[0],
        POSTGRES[1],
        ("KINEGRAPH_STORE_DATA", "kept/dev.db"),
    ];
    let unverified = format!(
        "mode = \"production\"\n[store]\nkind = \"postgres\"\nurl = \"{URL}?sslmode=disable\"\n{CREDENTIAL}"
    );

    let file = postgres(in_development(Some(&text), &[], &[]));
    let variables = postgres(in_development(None, &[], &POSTGRES));
    let developing = refused(in_development(None, &[], &filed));
    let production = in_development(Some(&unverified), &[], &[]);

    assert_eq!(
        file,
        Postgres {
            encryption: Encryption::Verified { ca: Some(ca) },
            password_file: Some(password),
            schema: "flows".to_owned(),
            pool: NonZeroUsize::new(2).unwrap(),
            timeout: Duration::from_secs(20),
            ..defaulted()
        }
    );
    assert_eq!(file, postgres(settings(Some(&text), &[], &[])));
    assert_eq!(variables, defaulted());
    assert_eq!(developing, refused(settings(None, &[], &filed)));
    assert_eq!(developing.len(), 1);
    assert_eq!(developing[0].0, "store.data");
    assert_eq!(named(production), [("mode".to_owned(), Layer::File)]);
}
