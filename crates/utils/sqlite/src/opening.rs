// SPDX-License-Identifier: Apache-2.0
//! Opening a database: on a file that is there, on a file that is made where it is missing, or in memory, each connection with its settings given and read back; and opening a file that is there through a connection that is given its busy time alone, and reading its version through one.

use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, MAIN_DB, OpenFlags};

use crate::fault::{Fault, fault, held};
use crate::moving::version;

/// Opens the SQLite database in the file at `path`, which is there, with its settings; a connection waits `busy` for a lock that another holds.
///
/// The busy time is taken to the whole millisecond below it, and at most 2^31 − 1 of them, so one under a millisecond turns waiting off. An opening may wait it more than once: as it first reads the file, for the write lock where its ask for the write-ahead log is answered busy, and for other connections' reads to end as the file is switched to the log.
///
/// # Errors
///
/// [`Fault::Missing`] where no file is at `path`, and none is made. [`Fault::NotADatabase`] where the file is no SQLite database, or is damaged; [`Fault::Refused`] where the system refuses its reading or its writing; [`Fault::Busy`] where another connection holds it locked for longer than `busy`, or, as the file is switched to the write-ahead log, takes its write lock again in the instant after this one waited for it; [`Fault::Unsettled`] where a setting reads back as another value; [`Fault::Failed`] where SQLite fails otherwise.
pub fn open(path: &Path, busy: Duration) -> Result<Connection, Fault> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = opened(path, flags, Fault::Missing)?;
    settle(&connection, busy)?;
    Ok(connection)
}

/// Returns the version of the SQLite database in the file at `path`, which is there, as [`version`] reads it, through a connection that is opened as [`open`] opens one and given the busy time alone, as [`open`] gives it. No setting is written, so a database that is not to be opened is refused in the journal that it was in. Nothing of it changes but what SQLite does of itself as it opens and closes any database: a journal that a stopped writer left is rolled back and removed, and a log is written into its file and removed where this connection is the last to close.
///
/// # Errors
///
/// [`Fault::Missing`] where no file is at `path`, and none is made. [`Fault::NotADatabase`] where the file is no SQLite database, or what is read of it is damaged; [`Fault::Refused`] where the system refuses its reading or its writing, or the removing of a journal that a stopped writer left beside it, which is then rolled back into the file and stays; [`Fault::Busy`] where another connection holds it locked for longer than `busy`; [`Fault::Unsettled`] where the busy time reads back as another value; otherwise as [`version`] fails.
pub fn version_in(path: &Path, busy: Duration) -> Result<u32, Fault> {
    version(&open_unsettled(path, busy)?)
}

/// Opens the SQLite database in the file at `path`, which is there, as [`open`] opens one, and gives the connection its busy time alone, as [`open`] gives it: no other setting is written, so a database read through it stays in the journal that it was in, and it may be refused before anything of it changes. Nothing of it changes but what SQLite does of itself as it opens and closes any database, as [`version_in`] says.
///
/// # Errors
///
/// As [`version_in`] fails, but for what reading the version meets.
pub fn open_unsettled(path: &Path, busy: Duration) -> Result<Connection, Fault> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = opened(path, flags, Fault::Missing)?;
    busy_time(&connection, busy)?;
    Ok(connection)
}

/// Opens the SQLite database in the file at `path`, with its settings, and makes the file where it is missing, with the folders above it; a connection waits `busy` for a lock that another holds, as [`open`] says.
///
/// # Errors
///
/// [`Fault::Unmade`] where the file is missing and the system refuses to make it, or a folder above it; otherwise as [`open`].
pub fn make(path: &Path, busy: Duration) -> Result<Connection, Fault> {
    if let Some(folder) = path
        .parent()
        .filter(|folder| !folder.as_os_str().is_empty())
    {
        fs::create_dir_all(folder).map_err(|_| Fault::Unmade)?;
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_CREATE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = opened(path, flags, Fault::Unmade)?;
    settle(&connection, busy)?;
    Ok(connection)
}

/// Opens the file at `path` with `flags`, as [`once`] does, and once more where the first is [`Fault::Refused`] and the system then says that a file is there: another may have made the file in between, as two that make one new file at once do. SQLite then cannot open a file that it did not find, or opens read-only the file that it found as it looked again; the second opening finds it whole. Only what the second meets is the fault.
fn opened(path: &Path, flags: OpenFlags, absent: Fault) -> Result<Connection, Fault> {
    once(path, flags, absent.clone()).or_else(|first| {
        if first == Fault::Refused && matches!(path.try_exists(), Ok(true)) {
            once(path, flags, absent)
        } else {
            Err(first)
        }
    })
}

/// Opens the file at `path` with `flags` once, and returns `absent` where SQLite cannot open it and the system says that no file is there, not where it refuses to say: what the system did is read from the outcome, and not looked for first, so that no file made or removed in between is misread.
///
/// A file that the system lets SQLite read and not write is opened read-only, with no word from SQLite: it is [`Fault::Refused`], since nothing could be kept in it.
fn once(path: &Path, flags: OpenFlags, absent: Fault) -> Result<Connection, Fault> {
    let connection = Connection::open_with_flags(path, flags).map_err(|error| {
        if error.sqlite_error_code() == Some(ErrorCode::CannotOpen)
            && matches!(path.try_exists(), Ok(false))
        {
            absent
        } else {
            fault(&error)
        }
    })?;
    if connection
        .is_readonly(MAIN_DB)
        .map_err(|error| fault(&error))?
    {
        return Err(Fault::Refused);
    }
    Ok(connection)
}

/// Opens a SQLite database in memory, which only this connection reaches and which is lost with it, with `foreign_keys = ON`.
///
/// # Errors
///
/// [`Fault::Unsettled`] where the setting reads back as another value, and [`Fault::Failed`] where SQLite fails.
pub fn memory() -> Result<Connection, Fault> {
    let connection = Connection::open_in_memory().map_err(|error| fault(&error))?;
    keys(&connection)?;
    Ok(connection)
}

/// Gives a connection to a file its busy time, the write-ahead log, `synchronous = FULL` and `foreign_keys = ON`, in that order, and reads each back.
fn settle(connection: &Connection, busy: Duration) -> Result<(), Fault> {
    busy_time(connection, busy)?;
    held("journal_mode", &journal(connection)?, "wal")?;
    connection
        .pragma_update(None, "synchronous", "FULL")
        .map_err(|error| fault(&error))?;
    held("synchronous", &value(connection, "synchronous")?, "2")?;
    keys(connection)
}

/// Gives a connection its busy time, `busy` to the whole millisecond below it and at most 2^31 − 1 of them, and reads it back.
pub(crate) fn busy_time(connection: &Connection, busy: Duration) -> Result<(), Fault> {
    let milliseconds = i32::try_from(busy.as_millis()).unwrap_or(i32::MAX);
    connection
        .pragma_update(None, "busy_timeout", milliseconds)
        .map_err(|error| fault(&error))?;
    held(
        "busy_timeout",
        &value(connection, "busy_timeout")?,
        &milliseconds.to_string(),
    )
}

/// Asks for the write-ahead log, and returns the journal that the database then has.
///
/// On a file in the rollback journal, the switch writes the file's header, and SQLite answers it busy at once, asking no busy handler, where another connection holds the write lock: among others, one that switches the same new file at the same time. So where it is answered busy, the connection waits for the write lock by beginning a transaction that takes it, which waits the busy time, ends that transaction, and asks once more. The second ask finds the log already there, or the write lock free. It is answered busy at once where another connection took the write lock again in the instant between and holds it alone; and once the busy time has passed where another holds the file for longer: one that reads it in the rollback journal, since a switch waits for every read to end, through the busy handler, as the first ask did too, or one that writes it or holds it whole, since the ask first waits to read the file.
fn journal(connection: &Connection) -> Result<String, Fault> {
    match logged(connection) {
        Err(Fault::Busy) => {
            connection
                .execute_batch("BEGIN IMMEDIATE; ROLLBACK")
                .map_err(|error| fault(&error))?;
            logged(connection)
        }
        answer => answer,
    }
}

/// Asks for the write-ahead log once, and returns the journal that the database then has.
fn logged(connection: &Connection) -> Result<String, Fault> {
    connection
        .pragma_update_and_check(None, "journal_mode", "wal", |row| row.get(0))
        .map_err(|error| fault(&error))
}

/// Gives a connection `foreign_keys = ON`, and reads it back.
pub(crate) fn keys(connection: &Connection) -> Result<(), Fault> {
    foreign_keys(connection, &Keys::On)
}

/// Whether a connection's foreign keys are held.
pub(crate) enum Keys {
    /// `foreign_keys = ON`: each write is refused where it would leave a reference to no row.
    On,
    /// `foreign_keys = OFF`: no reference is held, as a move runs.
    Off,
}

/// Gives a connection `foreign_keys` as `keys` says, and reads it back. Outside a transaction alone does it change anything.
pub(crate) fn foreign_keys(connection: &Connection, keys: &Keys) -> Result<(), Fault> {
    let (given, read) = match keys {
        Keys::On => ("ON", "1"),
        Keys::Off => ("OFF", "0"),
    };
    connection
        .pragma_update(None, "foreign_keys", given)
        .map_err(|error| fault(&error))?;
    held("foreign_keys", &value(connection, "foreign_keys")?, read)
}

/// Returns the value of the whole-number setting `setting`, as its digits.
fn value(connection: &Connection, setting: &str) -> Result<String, Fault> {
    connection
        .pragma_query_value(None, setting, |row| row.get::<_, i64>(0))
        .map(|value| value.to_string())
        .map_err(|error| fault(&error))
}
