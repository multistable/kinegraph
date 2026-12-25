// SPDX-License-Identifier: Apache-2.0
//! `migrate` moves the store that the settings name forward by the program's moves, making it where it is missing, and its line's result is the versions that it left and found; or its line is the store's refusal, followed by the descriptions of `migrate` and of the program, and it exits with its class (versions §3, command line §2, §5).
//!
//! The program has two moves, the one that makes releases' tables and the one that makes runs', so its version is 2, and a store that is older is one at version 1, as a build of releases' move alone made it, or at version 0. `not_moved` with `table` is held in `kinegraph-store`'s own tests: a file at version 0 that holds a row that references no row reaches it through the program too, but planting that row takes SQLite's library, which these tests do not name.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

use output::{NoFile, ProgramRefusal, StoreRefused};
use serde_json::{Value, json};

use crate::lines::{parts, said};
use crate::shared::folder;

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

/// Returns the line of `migrate` whose result is `result`, written as JSON, run with nothing: the line's version, `ok`, the command, `args` as `{}`, the result, and no next action, byte for byte.
fn result(result: &str) -> String {
    format!(
        "{{\"format_version\":1,\"ok\":true,\"command\":\"kinegraph migrate\",\"args\":{{}},\"result\":{result},\"next_actions\":[]}}\n"
    )
}

/// Returns what `migrate` wrote of `ran`, which `refusal` refused: the parts that [`said`] gives of each line, its standard error and its exit, beside what they are to be, the line of `refusal` alone, nothing on standard error, and `exit`.
fn refused(ran: &Output, refusal: &ProgramRefusal, exit: i32) -> [(Value, String, Option<i32>); 2] {
    let (out, err, code) = streams(ran);
    let lines: Vec<Value> = out.lines().map(parts).collect();
    [
        (Value::from(lines), err, code),
        (json!([said("migrate", refusal)]), String::new(), Some(exit)),
    ]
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
pub(crate) fn version(data: &Path) -> i32 {
    let file = fs::read(data).unwrap();
    i32::from_be_bytes(file[USER_VERSION..USER_VERSION + 4].try_into().unwrap())
}

/// Writes `version` as the store's version of the file at `data`, in the four bytes of its header that SQLite's file format gives the user version, big-endian, at offset 60.
///
/// It is called only once the program that made the file has ended, which closed its connection and so wrote back to the file all that its write-ahead log held: no newer copy of the header waits in a log. Where a `-wal` file is there all the same, it fails the test rather than write.
pub(crate) fn written(data: &Path, version: i32) {
    let log = PathBuf::from(format!("{}-wal", data.display()));
    assert!(!log.exists(), "{} is there", log.display());
    let mut file = fs::read(data).unwrap();
    file[USER_VERSION..USER_VERSION + 4].copy_from_slice(&version.to_be_bytes());
    fs::write(data, file).unwrap();
}

/// A store that is missing is made, with the folder above it, at its build's version, and a second `migrate` finds it there and leaves it.
///
/// Scenario: `migrate` is run on a store whose file is in a folder that is not there; then again.
///
/// Expected behavior:
/// - the first prints the line whose result is `{"left":2}`, with no `found`, byte for byte, says nothing on standard error, and exits 0;
/// - the second prints the line whose result is `{"left":2,"found":2}`, and exits 0;
/// - the file holds version 2.
#[test]
fn a_missing_store_is_made_and_found_by_the_next() {
    let data = folder("missing").join("kinegraph").join("store.db");

    let first = streams(&migrated(&data));
    let again = streams(&migrated(&data));

    assert_eq!(
        first,
        (
            "{\"format_version\":1,\"ok\":true,\"command\":\"kinegraph migrate\",\"args\":{},\"result\":{\"left\":2},\"next_actions\":[]}\n".to_owned(),
            String::new(),
            Some(0)
        )
    );
    assert_eq!(
        again,
        (result(r#"{"left":2,"found":2}"#), String::new(), Some(0))
    );
    assert_eq!(version(&data), 2);
}

/// A store that is older is moved to its build's version, and says the version that it was found at.
///
/// Scenario: `migrate` is run on an empty file, which SQLite reads as a database at version 0.
///
/// Expected behavior:
/// - its line's result is `{"left":2,"found":0}`, and it exits 0;
/// - the file holds version 2.
#[test]
fn an_older_store_is_moved_and_says_the_version_found() {
    let data = folder("older").join("store.db");
    fs::write(&data, "").unwrap();

    let ran = streams(&migrated(&data));

    assert_eq!(
        ran,
        (result(r#"{"left":2,"found":0}"#), String::new(), Some(0))
    );
    assert_eq!(version(&data), 2);
}

/// A result carries what `migrate` ran with: the settings file that `--config` named, as it was given.
///
/// Scenario: in a folder that holds a settings file that names a `sqlite` store in `store.db`, `migrate` is run with `--config settings.toml` and no variable.
///
/// Expected behavior:
/// - its line is the result `{"left":2}` with `args` as `{"config":"settings.toml"}`, byte for byte, nothing on standard error, and exit 0;
/// - the store is made in the folder.
#[test]
fn a_result_carries_the_settings_file_that_it_ran_with() {
    let at = folder("configured");
    fs::write(
        at.join("settings.toml"),
        "[store]\nkind = \"sqlite\"\ndata = \"store.db\"\n",
    )
    .unwrap();

    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .args(["migrate", "--config", "settings.toml"])
        .env_clear()
        .current_dir(&at)
        .output()
        .unwrap();

    let line = "{\"format_version\":1,\"ok\":true,\"command\":\"kinegraph migrate\",\"args\":{\"config\":\"settings.toml\"},\"result\":{\"left\":2},\"next_actions\":[]}\n";
    assert_eq!(streams(&ran), (line.to_owned(), String::new(), Some(0)));
    assert_eq!(version(&at.join("store.db")), 2);
}

/// A store that is newer than its build is refused as `version`, and left as it is.
///
/// Scenario: a store made by `migrate` is given version 3 in its file's header, once the program has ended; `migrate` is run on it.
///
/// Expected behavior:
/// - nothing on standard error, and exit 4, `refused`;
/// - standard output is the line of the refusal `store_refused` with `version`, the build at 2 and the store at 3, followed by the descriptions of `migrate` and of the program;
/// - the file still holds version 3.
#[test]
fn a_newer_store_is_refused_as_its_version() {
    let data = folder("newer").join("store.db");
    migrated(&data);
    written(&data, 3);

    let ran = migrated(&data);

    let refusal = ProgramRefusal::StoreRefused(StoreRefused::Version {
        server_version: 2,
        store_version: Some(3),
    });
    let [ran, expected] = refused(&ran, &refusal, 4);
    assert_eq!(ran, expected);
    assert_eq!(version(&data), 3);
}

/// A store in memory is refused, since no other invocation reaches it.
///
/// Scenario: `migrate` is run on a `memory` store, which names no file.
///
/// Expected behavior:
/// - nothing on standard error, and exit 4;
/// - standard output is the line of the refusal `store_refused` with `memory`, with what it ran with, `{}`, byte for byte.
#[test]
fn a_store_in_memory_is_refused() {
    let ran = Command::new(env!("CARGO_BIN_EXE_kinegraph"))
        .arg("migrate")
        .env_clear()
        .env("KINEGRAPH_STORE_KIND", "memory")
        .output()
        .unwrap();

    let refusal = ProgramRefusal::StoreRefused(StoreRefused::Memory);
    let [read, expected] = refused(&ran, &refusal, 4);
    assert_eq!(read, expected);
    let line: Value = serde_json::from_slice(&ran.stdout).unwrap();
    assert_eq!(
        (
            &line["args"],
            &line["error"]["code"],
            &line["error"]["details"]
        ),
        (&json!({}), &json!("refused"), &json!({"why": "memory"}))
    );
}

/// A file that is not a SQLite database is refused as no store, with its path, and left as it is.
///
/// Scenario: `migrate` is run on a file that holds a line of text.
///
/// Expected behavior:
/// - nothing on standard error, and exit 4;
/// - standard output is the line of the refusal `store_refused` with `not_a_store` and the file's path;
/// - the file still holds its line.
#[test]
fn a_file_that_is_no_database_is_refused_as_no_store() {
    let data = folder("no-database").join("store.db");
    let line =
        "not a database, but a line of text that runs well past a header's hundred bytes, and on\n";
    fs::write(&data, line).unwrap();

    let ran = migrated(&data);

    let refusal = ProgramRefusal::StoreRefused(StoreRefused::NotAStore {
        path: data.display().to_string(),
    });
    let [ran, expected] = refused(&ran, &refusal, 4);
    assert_eq!(ran, expected);
    assert_eq!(fs::read_to_string(&data).unwrap(), line);
}

/// Two `migrate`s that run at once on one missing store each leave it at their build's version, and make it once.
///
/// Scenario: two `migrate`s are started at once on a store whose file is missing, and both are waited for; then a third is run on it.
///
/// Expected behavior:
/// - each exits 0, says nothing on standard error, and its line's result is that it left 2;
/// - exactly one gives no `found` or `found` 0, the one that made the first move, and the other gives `found` 1 or 2, as far as the first had moved the store as it read its version;
/// - the third finds the store at 2 and leaves it there: its result is `{"left":2,"found":2}`, and it exits 0.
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
    let third = streams(&migrated(&data));

    let given =
        |out: &str| -> Value { serde_json::from_str::<Value>(out).unwrap()["result"].clone() };
    for (out, err, code) in &both {
        assert_eq!(given(out)["left"], 2, "{both:?}");
        assert_eq!((err.as_str(), *code), ("", Some(0)), "{both:?}");
    }
    let mut found: Vec<_> = (both.iter())
        .map(|(out, _, _)| given(out).get("found").and_then(Value::as_u64).unwrap_or(0))
        .collect();
    found.sort_unstable();
    assert!(matches!(found[..], [0, 1 | 2]), "{both:?}");
    assert_eq!(
        third,
        (result(r#"{"left":2,"found":2}"#), String::new(), Some(0))
    );
}

/// A move whose statement SQLite refuses is not made: the store is refused as `not_moved`, with what SQLite said, and stays at the version before it.
///
/// Scenario: a store made by `migrate`, which holds releases' tables, is given version 0 in its file's header, once the program has ended; `migrate` is run on it, and the move that makes the tables meets them there.
///
/// Expected behavior:
/// - nothing on standard error, and exit 4;
/// - standard output is one line, the refusal `store_refused` with `not_moved`, the build at 2 and the store at 0, and what SQLite said, that a table already exists;
/// - the file still holds version 0.
#[test]
fn a_move_whose_table_is_there_already_is_not_moved() {
    let data = folder("table-there").join("store.db");
    migrated(&data);
    written(&data, 0);

    let (out, err, code) = streams(&migrated(&data));

    let line = parts(&out);
    let details = &line["details"];
    assert_eq!((err.as_str(), code), ("", Some(4)));
    assert_eq!(out.lines().count(), 1, "{out}");
    assert_eq!(line["reason"], "store_refused", "{out}");
    assert_eq!(
        (
            &details["why"],
            &details["server_version"],
            &details["store_version"]
        ),
        (&json!("not_moved"), &json!(2), &json!(0)),
        "{out}"
    );
    assert!(
        details["said"].as_str().unwrap().contains("already exists"),
        "{out}"
    );
    assert_eq!(version(&data), 0);
}

/// Settings that are not read are refused by `migrate` as a start refuses them, and no store is reached: a settings file that is not there is `no_file` with its path, and exits 3, and a setting that does not pass is `settings_refused` with its refusal, and exits 6.
///
/// Scenario: `migrate` is run with `--config` naming a file that is not there, then with `--listen x`, each on a `sqlite` store whose file is missing.
///
/// Expected behavior:
/// - nothing on standard error each time, and the line of the refusal on standard output, followed by the descriptions of `migrate` and of the program;
/// - the first is `no_file` with the file's path, and exits 3, `not_found`;
/// - the second is `settings_refused`, of one setting, `listen` from the option, and exits 6, `invalid_input`;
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

    let path = missing.display().to_string();
    let [no_file, expected] = refused(&no_file, &ProgramRefusal::NoFile(NoFile { path }), 3);
    assert_eq!(no_file, expected);
    let (out, err, code) = streams(&no_listen);
    let line = parts(&out);
    assert_eq!((err.as_str(), code), ("", Some(6)), "{out}");
    assert_eq!(
        (&line["reason"], &line["details"]["count"], &line["next"]),
        (
            &json!("settings_refused"),
            &json!(1),
            &json!(["kinegraph describe migrate", "kinegraph describe"])
        ),
        "{out}"
    );
    let setting = &line["details"]["settings"][0];
    assert_eq!(
        (&setting["setting"], &setting["layer"]),
        (&json!("listen"), &json!("option"))
    );
    assert!(!data.exists());
}
