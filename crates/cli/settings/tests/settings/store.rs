// SPDX-License-Identifier: Apache-2.0
//! Where the server keeps its store, as `store.kind` and `store.data` say (settings §2), and what a start refuses of them (settings §4, rules 2, 3 and 8).

use std::cell::Cell;
use std::ffi::OsString;
use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt as _;
use std::path::PathBuf;

use kinegraph_settings::{Given, Layer, NotRead, Settings, Store, read};

use crate::given::{SQLITE, folder, named, refused, settings, written};
use crate::layers::cell;

/// One listed credential, as the file writes it, so that a server in production is refused for its store alone.
const CREDENTIAL: &str = r#"
[[access.credentials]]
name = "ci"
role = "operator"
space = "north"
sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
"#;

/// Returns the store of the settings that `read` gives.
///
/// # Panics
///
/// Where the settings are not read.
fn kept(read: Result<Settings, NotRead>) -> Store {
    match read {
        Ok(settings) => settings.store().clone(),
        Err(not_read) => panic!("the settings are not read: {not_read:?}"),
    }
}

/// A start that is given nothing keeps its store in SQLite, in the file of the page's default, read from the folder that the program was started in.
///
/// Scenario: the settings are read with no file, no variable and no option, the tests' folder standing for the one that the program was started in.
///
/// Expected behavior:
/// - the page's defaults are `sqlite` and `.kinegraph/dev.db`;
/// - the store is in SQLite, in `.kinegraph/dev.db` under the tests' folder, which is not there and is not refused.
#[test]
fn a_start_given_nothing_keeps_a_sqlite_store_in_its_folder() {
    let store = kept(settings(None, &[], &[]));

    assert_eq!(cell("store.kind", 3), "sqlite");
    assert_eq!(cell("store.data", 3), ".kinegraph/dev.db");
    assert_eq!(
        store,
        Store::Sqlite {
            data: folder().join(".kinegraph/dev.db")
        }
    );
}

/// The store is kept where `store.kind` and `store.data` say, each from the last layer that gives it, and a relative path is read from the folder that the program was started in.
///
/// Scenario: `store.kind` is given `memory` by its variable, then by the file; `sqlite` is given by the file with `store.data` relative there; then with an absolute `store.data` by its variable; then with `store.data` by the file and by its variable; then `store.data` is given an empty text by its variable.
///
/// Expected behavior:
/// - the first two are in memory;
/// - the third is in the relative file, under the tests' folder; the fourth in the absolute file, as it was given; the fifth in the variable's file;
/// - the last is refused, as `store.data` from the variable, with the change that sets it to a path.
#[test]
fn the_store_is_kept_where_its_kind_and_its_file_say() {
    let absolute = folder().join("absolute/two.db");
    let absolute = absolute.to_str().unwrap();

    let variable = kept(settings(None, &[], &[("KINEGRAPH_STORE_KIND", "memory")]));
    let file = kept(settings(Some("[store]\nkind = \"memory\""), &[], &[]));
    let relative = kept(settings(
        Some("[store]\nkind = \"sqlite\"\ndata = \"stores/one.db\""),
        &[],
        &[],
    ));
    let whole = kept(settings(None, &[], &[("KINEGRAPH_STORE_DATA", absolute)]));
    let over = kept(settings(
        Some("[store]\ndata = \"one.db\""),
        &[],
        &[("KINEGRAPH_STORE_DATA", "two.db")],
    ));
    let empty = settings(None, &[], &[("KINEGRAPH_STORE_DATA", "")]);

    assert_eq!([variable, file], [Store::Memory, Store::Memory]);
    assert_eq!(
        [relative, whole, over],
        [
            folder().join("stores/one.db"),
            PathBuf::from(absolute),
            folder().join("two.db"),
        ]
        .map(|data| Store::Sqlite { data })
    );
    assert_eq!(
        refused(empty),
        [(
            "store.data".to_owned(),
            Layer::Variable,
            "Set `KINEGRAPH_STORE_DATA` to a path, or unset it.".to_owned()
        )]
    );
}

/// `postgres`, which this server does not keep yet, is refused as a kind that `store.kind` does not take, and each of its six settings as a key that names no setting; the rule of production's store, which rests on `store.kind`, is not judged where `store.kind` is refused.
///
/// Scenario: a file in production that lists a credential writes `[store]` with `kind = "postgres"`, `url`, `ca`, `password_file`, `schema`, `pool` and `timeout`; then `KINEGRAPH_STORE_KIND` is given `postgres`.
///
/// Expected behavior:
/// - the file is refused seven times, in this order: each of the six keys, from the file, to be removed; then `store.kind`, from the file, to be written as `memory` or `sqlite`; and no refusal of `mode`;
/// - the variable is refused once, as `store.kind`, to be set to `memory` or `sqlite` or unset.
#[test]
fn postgres_is_refused_as_a_kind_and_its_settings_as_keys_this_server_does_not_read() {
    let file = format!(
        r#"mode = "production"

[store]
kind = "postgres"
url = "postgresql://kinegraph@db.example.com:5432/kinegraph"
ca = "/etc/kinegraph/db-ca.pem"
password_file = "/run/secrets/kinegraph/db-password"
schema = "kinegraph"
pool = 8
timeout = 10
{CREDENTIAL}"#
    );

    let written = refused(settings(Some(&file), &[], &[]));
    let variable = refused(settings(None, &[], &[("KINEGRAPH_STORE_KIND", "postgres")]));

    let removed = ["url", "ca", "password_file", "schema", "pool", "timeout"].map(|key| {
        let name = format!("store.{key}");
        let change = format!("Remove `{name}`: this server reads no setting by that name.");
        (name, Layer::File, change)
    });
    let kind = (
        "store.kind".to_owned(),
        Layer::File,
        "Write `store.kind` in the file as `memory` or `sqlite`.".to_owned(),
    );
    assert_eq!(written, [removed.to_vec(), vec![kind]].concat());
    assert_eq!(
        variable,
        [(
            "store.kind".to_owned(),
            Layer::Variable,
            "Set `KINEGRAPH_STORE_KIND` to `memory` or `sqlite`, or unset it.".to_owned()
        )]
    );
}

/// A server in production says where its store is, and does not keep it in memory (settings §4.2): production's own `store.kind` is none, and a store in memory is lost when the server stops.
///
/// Scenario: a start in production that lists a credential is given no store, by its option and then by its variable; then `store.data` alone, with no `store.kind`; then `memory` by the variable of `store.kind`, and then by the file; then a `sqlite` store by its variables; then a start in development is given `memory`.
///
/// Expected behavior:
/// - with no store, it is refused as `mode`, from the layer that gave it, with the change that gives `store.kind`; with `store.data` alone, so too, and once: the file is not refused beside it, since no kind is said;
/// - with `memory`, it is refused as `store.kind`, from the layer that gave it, with the change that keeps the store in `sqlite`;
/// - the `sqlite` store is read, in its file under the tests' folder; and in development, a store in memory is read.
#[test]
fn a_server_in_production_says_where_its_store_is_and_keeps_it_out_of_memory() {
    let unsaid = "Give `store.kind`, and for `sqlite` its `store.data`: in production a server keeps its store where its settings say, and no default says where.";
    let lost = "Keep the store in `sqlite`, or run in `development`: a store in `memory` is lost when the server stops.";
    let production = [("--mode", "production")];
    let memory = [("KINEGRAPH_STORE_KIND", "memory")];
    let in_file = format!("[store]\nkind = \"memory\"\n{CREDENTIAL}");

    let option = settings(Some(CREDENTIAL), &production, &[]);
    let variable = settings(Some(CREDENTIAL), &[], &[("KINEGRAPH_MODE", "production")]);
    let data_alone = settings(
        Some(CREDENTIAL),
        &production,
        &[("KINEGRAPH_STORE_DATA", "production.db")],
    );
    let by_variable = settings(Some(CREDENTIAL), &production, &memory);
    let by_file = settings(Some(&in_file), &production, &[]);
    let sqlite = settings(Some(CREDENTIAL), &production, &SQLITE);
    let development = settings(None, &[], &memory);

    assert_eq!(
        refused(option),
        [("mode".to_owned(), Layer::Option, unsaid.to_owned())]
    );
    assert_eq!(named(variable), [("mode".to_owned(), Layer::Variable)]);
    assert_eq!(
        refused(data_alone),
        [("mode".to_owned(), Layer::Option, unsaid.to_owned())]
    );
    assert_eq!(
        refused(by_variable),
        [("store.kind".to_owned(), Layer::Variable, lost.to_owned())]
    );
    assert_eq!(named(by_file), [("store.kind".to_owned(), Layer::File)]);
    assert_eq!(
        kept(sqlite),
        Store::Sqlite {
            data: folder().join("production.db")
        }
    );
    assert_eq!(kept(development), Store::Memory);
}

/// A `sqlite` store has its file, and a store of another kind is given none (settings §4.3); a default refuses nothing by being there.
///
/// Scenario: a start in production that lists a credential is given `sqlite` by the variable of `store.kind`, and no `store.data`; then a start in development is given `memory` with `store.data`, by the file and then by its variable; then a start in production is given `memory` by the file and `store.data` by its variable; then a start in development is given `memory` alone, beside the default `store.data`.
///
/// Expected behavior:
/// - the first is refused as `store.kind`, from the variable, with the change that gives `store.data`;
/// - the second and third are refused as `store.data`, from the layer that gave it, with the change that removes it;
/// - the fourth is refused twice: `store.kind`, from the file, for production, then `store.data`, from the variable;
/// - the last is read, in memory.
#[test]
fn a_sqlite_store_has_its_file_and_a_store_of_another_kind_has_none() {
    let unfiled =
        "Give `store.data`, the file of a `sqlite` store: in production it has no default.";
    let filed = "Remove `store.data`, or keep the store in `sqlite`: `store.data` is the file of a `sqlite` store, and this one is in `memory`.";
    let production = [("--mode", "production")];
    let memory = [("KINEGRAPH_STORE_KIND", "memory")];

    let sqlite = settings(
        Some(CREDENTIAL),
        &production,
        &[("KINEGRAPH_STORE_KIND", "sqlite")],
    );
    let in_file = settings(Some("[store]\ndata = \"one.db\""), &[], &memory);
    let by_variable = settings(None, &[], &[memory[0], ("KINEGRAPH_STORE_DATA", "one.db")]);
    let both = settings(
        Some(&format!("[store]\nkind = \"memory\"\n{CREDENTIAL}")),
        &production,
        &[("KINEGRAPH_STORE_DATA", "one.db")],
    );
    let defaulted = settings(None, &[], &memory);

    assert_eq!(
        refused(sqlite),
        [("store.kind".to_owned(), Layer::Variable, unfiled.to_owned())]
    );
    assert_eq!(
        refused(in_file),
        [("store.data".to_owned(), Layer::File, filed.to_owned())]
    );
    assert_eq!(
        named(by_variable),
        [("store.data".to_owned(), Layer::Variable)]
    );
    assert_eq!(
        named(both),
        [
            ("store.kind".to_owned(), Layer::File),
            ("store.data".to_owned(), Layer::Variable),
        ]
    );
    assert_eq!(kept(defaulted), Store::Memory);
}

/// A store's file that the server cannot read is refused, saying why and not repeating its path, and one that is missing is not, since whatever makes the store makes it, with the folders above it (settings §4.8). What the path is is asked before it is opened, and a path that names a folder is refused whether or not anything is there.
///
/// Scenario: `store.data` is given, by its variable, a folder; the null device, which is no regular file; a file that no one may read, which is let be read again once it has been tried; a path under a file, as though it were a folder; a path that ends in a separator, where nothing is, and then where a folder is; a path that ends in `/.`, and one that ends in `/..`, each where nothing is; a file that is there; and a file under folders that are not there, by its absolute path.
///
/// Expected behavior:
/// - the first eight are each refused as `store.data`, from the variable, with the change that names a file and says why: a folder; not a file; what the system says as the file is opened, and as the path under a file is asked; a folder's name, not a file's, four times; no change repeats the path;
/// - the last two are read, each a `sqlite` store in that file.
#[test]
fn a_store_file_that_cannot_be_read_is_refused_and_a_missing_one_is_not() {
    let there = folder().join(written(b"a store's file"));
    let closed = folder().join(written(b"a store's file"));
    std::fs::set_permissions(&closed, Permissions::from_mode(0o000)).unwrap();
    let under = there.join("store.db");
    let missing = folder().join("missing/deeper/store.db");
    let data = |path: &str| settings(None, &[], &[("KINEGRAPH_STORE_DATA", path)]);
    let said = |path: &PathBuf| std::fs::File::open(path).unwrap_err().to_string();
    let named = |path: &PathBuf| path.to_str().unwrap().to_owned();
    let ending = format!("{}/", named(&folder().join("stores")));
    let a_folder_ending = format!("{}/", named(&folder()));
    let dot = format!("{}/.", named(&folder().join("missing")));
    let dot_dot = format!("{}/..", named(&folder().join("missing")));

    let a_folder = refused(data(&named(&folder())));
    let null = refused(data("/dev/null"));
    let unread = refused(data(&named(&closed)));
    let closed_said = said(&closed);
    std::fs::set_permissions(&closed, Permissions::from_mode(0o600)).unwrap();
    let under_a_file = refused(data(&named(&under)));
    let under_said = said(&under);
    let ending_nowhere = refused(data(&ending));
    let ending_in_a_folder = refused(data(&a_folder_ending));
    let ending_in_dot = refused(data(&dot));
    let ending_in_dot_dot = refused(data(&dot_dot));
    let read_there = kept(data(&named(&there)));
    let read_missing = kept(data(&named(&missing)));

    let change = |why: &str| {
        let change = format!(
            "Name in `store.data` a file that this server can read, or one that is not there yet, which is made with the store: {why}."
        );
        [("store.data".to_owned(), Layer::Variable, change)]
    };
    let folder_named = "it names a folder, not a file";
    assert_eq!(a_folder, change("it is a folder"));
    assert_eq!(null, change("it is not a file"));
    assert_eq!(unread, change(&format!("it is not read: {closed_said}")));
    assert_eq!(
        under_a_file,
        change(&format!("it is not read: {under_said}"))
    );
    assert_eq!(ending_nowhere, change(folder_named));
    assert_eq!(ending_in_a_folder, change(folder_named));
    assert_eq!(ending_in_dot, change(folder_named));
    assert_eq!(ending_in_dot_dot, change(folder_named));
    assert_eq!(
        [read_there, read_missing],
        [there, missing].map(|data| Store::Sqlite { data })
    );
}

/// The folder that the program was started in is asked for the store's file only where its path is relative, and only for a `sqlite` store; where it is gone, a relative path is refused, the default's too, since the store's file could not be made.
///
/// Scenario: a start whose folder cannot be asked for is given an absolute `store.data`; then a store in memory; then nothing, so the default `.kinegraph/dev.db`.
///
/// Expected behavior:
/// - the first is read, in that file, and the second in memory, and the folder was not asked for;
/// - the third is refused as `store.data`, from its default, with the change that gives an absolute path; the folder was asked for.
#[test]
fn the_folder_is_asked_for_a_store_file_only_where_its_path_is_relative() {
    let absolute = folder().join("gone/store.db");
    let asked = Cell::new(false);
    let gone = || {
        asked.set(true);
        None
    };
    let given = |variables: &[(&str, &str)]| {
        let variables: Vec<(String, OsString)> = (variables.iter())
            .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
            .collect();
        move |name: &str| {
            (variables.iter())
                .find(|(variable, _)| variable == name)
                .map(|(_, value)| value.clone())
        }
    };
    let read_with = |variables: &dyn Fn(&str) -> Option<OsString>| {
        read(&Given {
            config: None,
            options: &[],
            variables,
            folder: &gone,
        })
    };

    let whole = read_with(&given(&[(
        "KINEGRAPH_STORE_DATA",
        absolute.to_str().unwrap(),
    )]));
    let memory = read_with(&given(&[("KINEGRAPH_STORE_KIND", "memory")]));
    let not_asked = !asked.get();
    let defaulted = read_with(&given(&[]));

    assert_eq!(kept(whole), Store::Sqlite { data: absolute });
    assert_eq!(kept(memory), Store::Memory);
    assert!(not_asked);
    assert_eq!(
        refused(defaulted),
        [(
            "store.data".to_owned(),
            Layer::Default,
            "Give `store.data` an absolute path, or start the server in a folder that is there: a relative path is read from the folder that the program was started in, which is gone.".to_owned()
        )]
    );
    assert!(asked.get());
}
