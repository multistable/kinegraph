// SPDX-License-Identifier: Apache-2.0
//! `migrate` moves the store that the settings name forward by the program's moves, making it where it is missing, and prints the versions that it left and found; or says the store's refusal, and exits with its class (versions §3, command line §5).
//!
//! The program has one move today, the one that makes releases' tables, so a store that is older is one at version 0. `not_moved` with `table` is held in `kinegraph-store`'s own tests: a file at version 0 that holds a row that references no row reaches it through the program too, but planting that row takes SQLite's library, which these tests do not name.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

use output::{StoreRefusal, StoreRefused};

/// Returns a folder of the test `name`'s own, under cargo's own temporary folder, emptied.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("kinegraph-migrate")
        .join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// Returns `kinegraph migrate` in development, with no option and the variables of a `sqlite` store in the file at `data` alone.
fn migrate(data: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kinegraph"));
    command
        .arg("migrate")
        .env_clear()
        .env("KINEGRAPH_STORE_KIND", "sqlite")
        .env("KINEGRAPH_STORE_DATA", data);
    command
}

/// Runs `kinegraph migrate` on a `sqlite` store in the file at `data`, and returns its two streams and its exit.
fn migrated(data: &Path) -> Output {
    migrate(data).output().unwrap()
}

/// Returns what the program says of `refusal`: one line on standard error, its reason, its details as JSON, and its fix.
fn said(refusal: &StoreRefusal) -> String {
    let StoreRefusal::Refused(refused) = refusal else {
        panic!("{refusal:?}");
    };
    format!(
        "kinegraph: {} {}: {}\n",
        refusal.reason(),
        serde_json::to_string(refused).unwrap(),
        refusal.fix()
    )
}

/// Returns the two streams of `ran`, as text, and its exit.
fn streams(ran: &Output) -> (String, String, Option<i32>) {
    (
        String::from_utf8(ran.stdout.clone()).unwrap(),
        String::from_utf8(ran.stderr.clone()).unwrap(),
        ran.status.code(),
    )
}

/// The place of a SQLite database's user version in its file: four bytes, big-endian, at offset 60 of its header, as SQLite's file format gives it. The store's version is that number.
const USER_VERSION: usize = 60;

/// Returns the store's version that the file at `data` holds in its header.
fn version(data: &Path) -> i32 {
    let file = fs::read(data).unwrap();
    i32::from_be_bytes(file[USER_VERSION..USER_VERSION + 4].try_into().unwrap())
}

/// Writes `version` as the store's version of the file at `data`, in the four bytes of its header that SQLite's file format gives the user version, big-endian, at offset 60.
///
/// It is called only once the program that made the file has ended, which closed its connection and so wrote back to the file all that its write-ahead log held: no newer copy of the header waits in a log. Where a `-wal` file is there all the same, it fails the test rather than write.
fn written(data: &Path, version: i32) {
    let log = PathBuf::from(format!("{}-wal", data.display()));
    assert!(!log.exists(), "{} is there", log.display());
    let mut file = fs::read(data).unwrap();
    file[USER_VERSION..USER_VERSION + 4].copy_from_slice(&version.to_be_bytes());
    fs::write(data, file).unwrap();
}

/// A store that is missing is made, with the folder above it, at the program's version, and a second `migrate` finds it there and leaves it.
///
/// Scenario: `migrate` is run on a store whose file is in a folder that is not there; then again.
///
/// Expected behavior:
/// - the first prints `{"left":1}`, with no `found`, says nothing on standard error, and exits 0;
/// - the second prints `{"left":1,"found":1}`, and exits 0;
/// - the file holds version 1.
#[test]
fn a_missing_store_is_made_and_found_by_the_next() {
    let data = folder("missing").join("kinegraph").join("store.db");

    let first = streams(&migrated(&data));
    let again = streams(&migrated(&data));

    assert_eq!(first, ("{\"left\":1}\n".to_owned(), String::new(), Some(0)));
    assert_eq!(
        again,
        (
            "{\"left\":1,\"found\":1}\n".to_owned(),
            String::new(),
            Some(0)
        )
    );
    assert_eq!(version(&data), 1);
}

/// A store that is older is moved to the program's version, and says the version that it was found at.
///
/// Scenario: `migrate` is run on an empty file, which SQLite reads as a database at version 0.
///
/// Expected behavior:
/// - it prints `{"left":1,"found":0}`, and exits 0;
/// - the file holds version 1.
#[test]
fn an_older_store_is_moved_and_says_the_version_found() {
    let data = folder("older").join("store.db");
    fs::write(&data, "").unwrap();

    let ran = streams(&migrated(&data));

    assert_eq!(
        ran,
        (
            "{\"left\":1,\"found\":0}\n".to_owned(),
            String::new(),
            Some(0)
        )
    );
    assert_eq!(version(&data), 1);
}

/// A store that is newer than the program is refused as `version`, and left as it is.
///
/// Scenario: a store made by `migrate` is given version 2 in its file's header, once the program has ended; `migrate` is run on it.
///
/// Expected behavior:
/// - nothing on standard output, and exit 4, `refused`;
/// - standard error is the refusal `store_refused` with `version`, the program at 1 and the store at 2;
/// - the file still holds version 2.
#[test]
fn a_newer_store_is_refused_as_its_version() {
    let data = folder("newer").join("store.db");
    migrated(&data);
    written(&data, 2);

    let ran = streams(&migrated(&data));

    let refusal = StoreRefusal::Refused(StoreRefused::Version {
        server_version: 1,
        store_version: Some(2),
    });
    assert_eq!(ran, (String::new(), said(&refusal), Some(4)));
    assert_eq!(version(&data), 2);
}

/// A store in memory is refused, since no other invocation reaches it.
///
/// Scenario: `migrate` is run on a `memory` store, which names no file.
///
/// Expected behavior:
/// - nothing on standard output, and exit 4;
/// - standard error is the refusal `store_refused` with `memory`.
#[test]
fn a_store_in_memory_is_refused() {
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("migrate")
        .env_clear()
        .env("KINEGRAPH_STORE_KIND", "memory")
        .output()
        .unwrap();

    let refusal = StoreRefusal::Refused(StoreRefused::Memory);
    assert_eq!(streams(&ran), (String::new(), said(&refusal), Some(4)));
}

/// A file that is not a SQLite database is refused as no store, with its path, and left as it is.
///
/// Scenario: `migrate` is run on a file that holds a line of text.
///
/// Expected behavior:
/// - nothing on standard output, and exit 4;
/// - standard error is the refusal `store_refused` with `not_a_store` and the file's path;
/// - the file still holds its line.
#[test]
fn a_file_that_is_no_database_is_refused_as_no_store() {
    let data = folder("no-database").join("store.db");
    let line =
        "not a database, but a line of text that runs well past a header's hundred bytes, and on\n";
    fs::write(&data, line).unwrap();

    let ran = streams(&migrated(&data));

    let refusal = StoreRefusal::Refused(StoreRefused::NotAStore {
        path: data.display().to_string(),
    });
    assert_eq!(ran, (String::new(), said(&refusal), Some(4)));
    assert_eq!(fs::read_to_string(&data).unwrap(), line);
}

/// Two `migrate`s that run at once on one missing store each leave it at the program's version, and make it once.
///
/// Scenario: two `migrate`s are started at once on a store whose file is missing, and both are waited for.
///
/// Expected behavior:
/// - each exits 0, says nothing on standard error, and prints that it left 1;
/// - exactly one prints no `found` or `found` 0, the one that made the first move, and the other prints `found` 1;
/// - the file holds version 1.
#[test]
fn two_that_migrate_one_store_at_once_both_leave_it_moved() {
    let data = folder("at-once").join("kinegraph").join("store.db");
    let start = || -> Child {
        migrate(&data)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };

    let both = [start(), start()].map(|child| streams(&child.wait_with_output().unwrap()));

    for (out, err, code) in &both {
        assert!(out.starts_with("{\"left\":1"), "{both:?}");
        assert_eq!((err.as_str(), *code), ("", Some(0)), "{both:?}");
    }
    let mut found: Vec<_> = (both.iter())
        .map(|(out, _, _)| {
            let result: serde_json::Value = serde_json::from_str(out).unwrap();
            result
                .get("found")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0)
        })
        .collect();
    found.sort_unstable();
    assert_eq!(found, [0, 1], "{both:?}");
    assert_eq!(version(&data), 1);
}

/// A move whose statement fails is not made: the store is refused as `not_moved`, with what SQLite said, and stays at the version before it.
///
/// Scenario: a store made by `migrate`, which holds releases' tables, is given version 0 in its file's header, once the program has ended; `migrate` is run on it, and the move that makes the tables meets them there.
///
/// Expected behavior:
/// - nothing on standard output, and exit 4;
/// - standard error is the refusal `store_refused` with `not_moved`, the program at 1 and the store at 0, and what SQLite said, that a table already exists;
/// - the file still holds version 0.
#[test]
fn a_move_whose_table_is_there_already_is_not_moved() {
    let data = folder("table-there").join("store.db");
    migrated(&data);
    written(&data, 0);

    let (out, err, code) = streams(&migrated(&data));

    let opens = r#"kinegraph: store_refused {"why":"not_moved","server_version":1,"store_version":0,"said":""#;
    assert_eq!((out.as_str(), code), ("", Some(4)));
    assert!(err.starts_with(opens), "{err}");
    assert!(err.contains("already exists"), "{err}");
    assert_eq!(err.lines().count(), 1, "{err}");
    assert_eq!(version(&data), 0);
}

/// Settings that are not read are refused by `migrate` as a start refuses them, and no store is reached: a settings file that is not there exits 3 with its path, and a setting that does not pass exits 6 with its refusal.
///
/// Scenario: `migrate` is run with `--config` naming a file that is not there, then with `--listen x`, each on a `sqlite` store whose file is missing.
///
/// Expected behavior:
/// - nothing on standard output each time, and one line on standard error;
/// - the first exits 3, `not_found`, and its line names the file's path;
/// - the second exits 6, `invalid_input`, and its line names `listen`;
/// - the store's file is not made.
#[test]
fn settings_that_are_not_read_are_refused_as_a_start_refuses_them() {
    let folder = folder("not-read");
    let data = folder.join("store.db");
    let missing = folder.join("settings.toml");

    let no_file = migrate(&data)
        .args(["--config", missing.to_str().unwrap()])
        .output()
        .unwrap();
    let no_listen = migrate(&data).args(["--listen", "x"]).output().unwrap();

    let (out, err, code) = streams(&no_file);
    assert_eq!(
        (out.as_str(), err.lines().count(), code),
        ("", 1, Some(3)),
        "{err}"
    );
    assert!(err.contains(&format!("`{}`", missing.display())), "{err}");
    let (out, err, code) = streams(&no_listen);
    assert_eq!(
        (out.as_str(), err.lines().count(), code),
        ("", 1, Some(6)),
        "{err}"
    );
    assert!(err.contains("listen"), "{err}");
    assert!(!data.exists());
}
