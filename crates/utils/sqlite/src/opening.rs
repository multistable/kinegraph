// SPDX-License-Identifier: Apache-2.0
//! Opening a database: on a file that is there, on a file that is made where it is missing, or in memory, each connection with its settings given and read back.

use std::fs;
use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags};

use crate::fault::{Fault, fault, held};

/// How many times a connection asks for the write-ahead log while the database is busy. Connections that open a new file at once each ask to switch its journal, and SQLite answers all but one busy at once, with no wait; asked again, the journal is the log already.
const ATTEMPTS: u32 = 3;

/// Opens the SQLite database in the file at `path`, which is there, with its settings; a connection waits `busy` for a lock that another holds, in whole milliseconds and at most 2^31 − 1 of them.
///
/// # Errors
///
/// [`Fault::Missing`] where no file is at `path`, and none is made. [`Fault::NotADatabase`] where the file is no SQLite database, or is damaged; [`Fault::Refused`] where the system refuses its reading or its writing; [`Fault::Busy`] where another connection holds it locked for longer than `busy`; [`Fault::Unsettled`] where a setting reads back as another value; [`Fault::Failed`] where SQLite fails otherwise.
pub fn open(path: &Path, busy: Duration) -> Result<Connection, Fault> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = opened(path, flags, Fault::Missing)?;
    settle(&connection, busy)?;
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

/// Opens the file at `path` with `flags`, and returns `absent` where SQLite cannot open it and no file is there: what the system did is read from the outcome, and not looked for first, so that no file made or removed in between is misread.
fn opened(path: &Path, flags: OpenFlags, absent: Fault) -> Result<Connection, Fault> {
    Connection::open_with_flags(path, flags).map_err(|error| {
        if error.sqlite_error_code() == Some(ErrorCode::CannotOpen) && !path.exists() {
            absent
        } else {
            fault(&error)
        }
    })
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
    let milliseconds = i32::try_from(busy.as_millis()).unwrap_or(i32::MAX);
    connection
        .pragma_update(None, "busy_timeout", milliseconds)
        .map_err(|error| fault(&error))?;
    let mut journal = logged(connection);
    for _ in 1..ATTEMPTS {
        if journal != Err(Fault::Busy) {
            break;
        }
        journal = logged(connection);
    }
    held("journal_mode", &journal?, "wal")?;
    connection
        .pragma_update(None, "synchronous", "FULL")
        .map_err(|error| fault(&error))?;
    held("synchronous", &value(connection, "synchronous")?, "2")?;
    held(
        "busy_timeout",
        &value(connection, "busy_timeout")?,
        &milliseconds.to_string(),
    )?;
    keys(connection)
}

/// Asks for the write-ahead log, and returns the journal that the database then has.
fn logged(connection: &Connection) -> Result<String, Fault> {
    connection
        .pragma_update_and_check(None, "journal_mode", "wal", |row| row.get(0))
        .map_err(|error| fault(&error))
}

/// Gives a connection `foreign_keys = ON`, and reads it back.
fn keys(connection: &Connection) -> Result<(), Fault> {
    connection
        .pragma_update(None, "foreign_keys", "ON")
        .map_err(|error| fault(&error))?;
    held("foreign_keys", &value(connection, "foreign_keys")?, "1")
}

/// Returns the value of the whole-number setting `setting`, as its digits.
fn value(connection: &Connection, setting: &str) -> Result<String, Fault> {
    connection
        .pragma_query_value(None, setting, |row| row.get::<_, i64>(0))
        .map(|value| value.to_string())
        .map_err(|error| fault(&error))
}
