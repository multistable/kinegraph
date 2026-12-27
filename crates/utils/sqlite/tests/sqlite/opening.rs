// SPDX-License-Identifier: Apache-2.0
//! A database is opened on a file that is there, on a file made where it is missing, in memory, or in memory shared by its name, with its settings; a file that is there is opened with its busy time alone, and its version read so; and what is no database, is missing or is refused is said by its fault.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use kinegraph_sqlite::{
    Connection, Fault, SharedMemory, make, memory, open, open_unsettled, version, version_in,
};

use crate::files::{PATIENT, folder};
use crate::journals::{hot, journaled, listing, tables};

/// Returns the journal of the database that `connection` reaches, as SQLite names it.
#[cfg(test)]
fn journal(connection: &Connection) -> String {
    connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .unwrap()
}

/// Returns the value of the whole-number setting `setting` of `connection`.
#[cfg(test)]
fn number(connection: &Connection, setting: &str) -> i64 {
    connection
        .query_row(&format!("PRAGMA {setting}"), [], |row| row.get(0))
        .unwrap()
}

/// A file that is missing is made, with the folders above it, and opened with the write-ahead log, `synchronous = FULL`, its busy time and `foreign_keys = ON`, at version 0.
///
/// Scenario: a database is made at `a/b/kept.db` in an empty folder, with a busy time of 1,234 ms.
///
/// Expected behavior:
/// - the file is there;
/// - its journal is `wal`, `synchronous` is `2`, `busy_timeout` is `1234` and `foreign_keys` is `1`;
/// - its version is 0.
#[test]
fn a_missing_file_is_made_with_its_folders_and_opened_with_its_settings() {
    let path = folder("made").join("a").join("b").join("kept.db");

    let made = make(&path, Duration::from_millis(1_234)).unwrap();

    assert!(path.is_file());
    assert_eq!(journal(&made), "wal");
    assert_eq!(number(&made, "synchronous"), 2);
    assert_eq!(number(&made, "busy_timeout"), 1_234);
    assert_eq!(number(&made, "foreign_keys"), 1);
    assert_eq!(version(&made), Ok(0));
}

/// `open` opens a file that is there, with its settings, and makes none where it is missing.
///
/// Scenario: a file that is missing is opened; then one is made, and opened again.
///
/// Expected behavior:
/// - the first opening is `Missing`, and no file is made;
/// - the second is opened with the write-ahead log and `foreign_keys = ON`, at version 0.
#[test]
fn a_file_that_is_there_is_opened_and_none_is_made() {
    let path = folder("opened").join("kept.db");

    let missing = open(&path, PATIENT).map(|_| ());
    let made = make(&path, PATIENT).map(|_| ());
    let opened = open(&path, PATIENT).unwrap();

    assert_eq!(missing, Err(Fault::Missing));
    assert_eq!(made, Ok(()));
    assert_eq!(journal(&opened), "wal");
    assert_eq!(number(&opened, "foreign_keys"), 1);
    assert_eq!(version(&opened), Ok(0));
}

/// A file that is there and is no SQLite database is said to be none, by `open` and by `make`, and is left as it was.
///
/// Scenario: a file holds a line of text, and is opened, then made.
///
/// Expected behavior:
/// - each is `NotADatabase`;
/// - the file still holds its line.
#[test]
fn a_file_that_is_no_database_is_said_to_be_none() {
    let path = folder("no-database").join("kept.db");
    let text = "a line of text, and no database at all, long enough to hold a header\n";
    fs::write(&path, text).unwrap();

    let opened = open(&path, PATIENT).map(|_| ());
    let made = make(&path, PATIENT).map(|_| ());

    assert_eq!(opened, Err(Fault::NotADatabase));
    assert_eq!(made, Err(Fault::NotADatabase));
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
}

/// `version_in` reads the version of a file that is there through a connection that is given its busy time alone: a file stays in the journal that it was in, and its folder holds what it held, but for what SQLite does of itself as it opens a database, which rolls back a journal that a stopped writer left. It makes no file where none is, says a file that is no database to be none, and refuses a file that may not be written, and one whose stopped writer's journal may not be removed.
///
/// Scenario: in one folder, a file in the rollback journal at version 5, an empty file, a file in the write-ahead log at version 0 that its last connection closed, a path where no file is, and a file that holds a line of text are read; in another, a file in the rollback journal at version 1 with the journal beside it that a writer left which stopped inside a transaction; in a third, the same in a folder that no one may write; in a fourth, a file in the rollback journal that no one may write.
///
/// Expected behavior:
/// - the first folder's five read as 5, 0, 0, `Missing` and `NotADatabase`, and the folder holds the same files after, each with the same bytes;
/// - the file whose writer stopped reads as 1, its journal is gone, and it holds the bytes that it held before the writer's transaction;
/// - the one in the folder that no one may write is `Refused`, rolled back into the bytes that it held before the writer's transaction, its journal beside it;
/// - the file that no one may write is `Refused`.
#[cfg(unix)]
#[test]
fn a_file_s_version_is_read_with_its_busy_time_alone() {
    use std::os::unix::fs::PermissionsExt;

    let at = folder("version-in");
    let journaled_at_5 = at.join("journaled.db");
    journaled(&journaled_at_5, 5);
    let empty = at.join("empty.db");
    fs::write(&empty, b"").unwrap();
    let logged = at.join("logged.db");
    drop(make(&logged, PATIENT).unwrap());
    let missing = at.join("missing.db");
    let text = at.join("text.db");
    fs::write(
        &text,
        "a line of text, and no database at all, long enough to hold a header\n",
    )
    .unwrap();
    let stopped = folder("version-in-stopped").join("kept.db");
    let unwritten = hot(&stopped, 1);
    let kept_in = folder("version-in-kept");
    let kept = kept_in.join("kept.db");
    let unwritten_kept = hot(&kept, 1);
    fs::set_permissions(&kept_in, fs::Permissions::from_mode(0o555)).unwrap();
    let closed = folder("version-in-closed").join("kept.db");
    journaled(&closed, 0);
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o444)).unwrap();
    let before = listing(&at);

    let read =
        [&journaled_at_5, &empty, &logged, &missing, &text].map(|path| version_in(path, PATIENT));
    let rolled_back = version_in(&stopped, PATIENT);
    let unremoved = version_in(&kept, PATIENT);
    let refused = version_in(&closed, PATIENT);

    fs::set_permissions(&kept_in, fs::Permissions::from_mode(0o755)).unwrap();
    fs::set_permissions(&closed, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(
        read,
        [
            Ok(5),
            Ok(0),
            Ok(0),
            Err(Fault::Missing),
            Err(Fault::NotADatabase)
        ]
    );
    assert_eq!(listing(&at), before);
    assert_eq!(rolled_back, Ok(1));
    assert_eq!(
        listing(stopped.parent().unwrap())
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>(),
        ["kept.db"]
    );
    assert_eq!(fs::read(&stopped).unwrap(), unwritten);
    assert_eq!(unremoved, Err(Fault::Refused));
    assert_eq!(
        listing(&kept_in)
            .into_iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>(),
        ["kept.db", "kept.db-journal"]
    );
    assert_eq!(fs::read(&kept).unwrap(), unwritten_kept);
    assert_eq!(refused, Err(Fault::Refused));
}

/// `version_in` takes a busy time past 2^31 − 1 ms with no panic, and the version is read.
///
/// Scenario: a file in the rollback journal at version 5 has its version read with the longest busy time that a `Duration` holds.
///
/// Expected behavior:
/// - it reads as 5.
#[test]
fn a_version_is_read_with_a_busy_time_past_the_most() {
    let path = folder("version-in-longest").join("kept.db");
    journaled(&path, 5);

    assert_eq!(version_in(&path, Duration::MAX), Ok(5));
}

/// A file whose folder cannot be made is unmade.
///
/// Scenario: a database is made at `taken/kept.db`, where `taken` is a file.
///
/// Expected behavior:
/// - it is `Unmade`.
#[test]
fn a_file_whose_folder_cannot_be_made_is_unmade() {
    let taken = folder("unmade").join("taken");
    fs::write(&taken, "").unwrap();

    let made = make(&taken.join("kept.db"), PATIENT).map(|_| ());

    assert_eq!(made, Err(Fault::Unmade));
}

/// A file that the system lets no one read or write is refused, by `open` and by `make`.
///
/// Scenario: a database is made, its connection closed, and its file's mode set to none; it is opened, then made.
///
/// Expected behavior:
/// - each is `Refused`.
#[cfg(unix)]
#[test]
fn a_file_that_the_system_refuses_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let path = folder("refused").join("kept.db");
    drop(make(&path, PATIENT).unwrap());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();

    let opened = open(&path, PATIENT).map(|_| ());
    let made = make(&path, PATIENT).map(|_| ());

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(opened, Err(Fault::Refused));
    assert_eq!(made, Err(Fault::Refused));
}

/// A file that the system lets be read and not written is refused, by `open` and by `make`, and not opened read-only.
///
/// Scenario: a database is made, its connection closed, and its file's mode set to reading by its owner alone; it is opened, then made.
///
/// Expected behavior:
/// - each is `Refused`.
#[cfg(unix)]
#[test]
fn a_file_that_the_system_lets_be_read_and_not_written_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let path = folder("read-only").join("kept.db");
    drop(make(&path, PATIENT).unwrap());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();

    let opened = open(&path, PATIENT).map(|_| ());
    let made = make(&path, PATIENT).map(|_| ());

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(opened, Err(Fault::Refused));
    assert_eq!(made, Err(Fault::Refused));
}

/// A file in a folder that the system lets no one search is refused, by `open` and by `make`, and not said to be missing.
///
/// Scenario: a database is made in a folder, its connection closed, and the folder's mode set to none; it is opened, then made.
///
/// Expected behavior:
/// - each is `Refused`.
#[cfg(unix)]
#[test]
fn a_file_in_a_folder_that_the_system_refuses_is_refused() {
    use std::os::unix::fs::PermissionsExt;

    let hidden = folder("hidden").join("hidden");
    let path = hidden.join("kept.db");
    drop(make(&path, PATIENT).unwrap());
    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o000)).unwrap();

    let opened = open(&path, PATIENT).map(|_| ());
    let made = make(&path, PATIENT).map(|_| ());

    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(opened, Err(Fault::Refused));
    assert_eq!(made, Err(Fault::Refused));
}

/// A connection whose journal reads back as another than the write-ahead log is unsettled.
///
/// Scenario: a database is made at the empty path, which SQLite opens as a temporary database of its own, whose journal stays `delete`.
///
/// Expected behavior:
/// - it is `Unsettled`, naming `journal_mode` and `delete`.
#[test]
fn a_journal_that_reads_back_as_another_is_unsettled() {
    let made = make(Path::new(""), PATIENT).map(|_| ());

    assert_eq!(
        made,
        Err(Fault::Unsettled {
            setting: "journal_mode",
            found: "delete".to_owned(),
        })
    );
}

/// A database in memory is at version 0, with `foreign_keys = ON`.
///
/// Scenario: a database is opened in memory.
///
/// Expected behavior:
/// - `foreign_keys` is `1`;
/// - its version is 0.
#[test]
fn a_database_in_memory_is_at_version_0_with_foreign_keys() {
    let kept = memory().unwrap();

    assert_eq!(number(&kept, "foreign_keys"), 1);
    assert_eq!(version(&kept), Ok(0));
}

/// Two connections to one shared database in memory reach one database: each reads what the other wrote, and each takes its busy time and `foreign_keys = ON`.
///
/// Scenario: a shared database in memory is made with a busy time of 1,234 ms, and a further connection is opened to it; the first makes a table `kept` and writes 1 in it; the second writes 2.
///
/// Expected behavior:
/// - the second lists the table `kept`, and the first reads 1 and 2 in it;
/// - `busy_timeout` is `1234` and `foreign_keys` is `1` on both.
#[test]
fn two_connections_to_one_shared_database_in_memory_read_each_other_s_writes() {
    let busy = Duration::from_millis(1_234);
    let (shared, first) = SharedMemory::made(busy).unwrap();
    let second = shared.open(busy).unwrap();
    first
        .execute_batch("CREATE TABLE kept (n INTEGER) STRICT; INSERT INTO kept VALUES (1);")
        .unwrap();
    second.execute("INSERT INTO kept VALUES (2)", []).unwrap();

    let mut read = first.prepare("SELECT n FROM kept ORDER BY n").unwrap();
    let kept: Vec<i64> = (read.query_map([], |row| row.get(0)).unwrap())
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(tables(&second), ["kept"]);
    assert_eq!(kept, [1, 2]);
    for connection in [&first, &second] {
        assert_eq!(number(connection, "busy_timeout"), 1_234);
        assert_eq!(number(connection, "foreign_keys"), 1);
    }
}

/// Two shared databases in memory of one process are two databases, as two stores in memory, or two tests', are.
///
/// Scenario: two shared databases in memory are made; the first is given a table `kept`.
///
/// Expected behavior:
/// - the second lists no table;
/// - the two compare as two.
#[test]
fn two_shared_databases_in_memory_are_two_databases() {
    let (one, first) = SharedMemory::made(PATIENT).unwrap();
    let (other, second) = SharedMemory::made(PATIENT).unwrap();
    first
        .execute_batch("CREATE TABLE kept (n INTEGER) STRICT;")
        .unwrap();

    assert_eq!(tables(&second), Vec::<String>::new());
    assert_ne!(one, other);
}

/// A file that another makes while it is opened is opened whole, and not refused: SQLite, which did not find it as it opened it for writing, may find it as it looks again, and open it read-only.
///
/// It bites by timing: where the opening is not made again, it is refused only in a round in which the file appears in that instant, so a break turns it red in some round, not in every one.
///
/// Scenario: two hundred times, on a new path, one thread makes the file while another opens it, at once, again and again until it is no longer missing, or until the maker has ended and the file is still missing.
///
/// Expected behavior:
/// - each time, both are opened.
#[test]
fn a_file_that_another_makes_meanwhile_is_opened_whole() {
    let root = folder("made-meanwhile");
    for round in 0..200 {
        let path = root.join(format!("{round}.db"));
        let start = Arc::new(Barrier::new(2));
        let maker = {
            let (path, start) = (path.clone(), Arc::clone(&start));
            thread::spawn(move || {
                start.wait();
                make(&path, PATIENT).map(drop)
            })
        };
        start.wait();
        let opened = loop {
            let ended = maker.is_finished();
            match open(&path, PATIENT) {
                Err(Fault::Missing) if ended => break Err(Fault::Missing),
                Err(Fault::Missing) => {}
                other => break other.map(drop),
            }
        };
        let made = maker.join().unwrap();

        assert_eq!(made, Ok(()), "round {round}");
        assert_eq!(opened, Ok(()), "round {round}");
    }
}

/// `open_unsettled` opens a file that is there with its busy time alone: the connection reads the file in the journal that it was in; it makes no file where none is.
///
/// Scenario: a file in the rollback journal at version 2 is opened with a busy time of 1,234 ms, its journal and its settings read through the connection, and the connection dropped; a path where no file is is opened.
///
/// Expected behavior:
/// - the connection reads the journal `delete`, `busy_timeout` `1234` and the version 2;
/// - the file's header says the rollback journal once the connection is dropped;
/// - the path where no file is is `Missing`, and no file is made there.
#[test]
fn a_file_is_opened_with_its_busy_time_alone() {
    let at = folder("open-unsettled");
    let journaled_at_2 = at.join("journaled.db");
    journaled(&journaled_at_2, 2);
    let missing = at.join("missing.db");

    let connection = open_unsettled(&journaled_at_2, Duration::from_millis(1_234)).unwrap();
    let read = (
        journal(&connection),
        number(&connection, "busy_timeout"),
        version(&connection),
    );
    drop(connection);
    let header = fs::read(&journaled_at_2).unwrap();
    let none = open_unsettled(&missing, PATIENT).map(|_| ());

    assert_eq!(read, ("delete".to_owned(), 1_234, Ok(2)));
    assert_eq!((header[18], header[19]), (1, 1));
    assert_eq!(none, Err(Fault::Missing));
    assert!(!missing.exists());
}
