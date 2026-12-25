// SPDX-License-Identifier: Apache-2.0
//! A database in memory that the connections of one process share by its name, through SQLite's `memdb` VFS.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rusqlite::{Connection, OpenFlags};

use crate::fault::{Fault, fault, held};
use crate::opening::{keys, value};

/// How many databases in memory this process has named, so that each takes a number that no other has.
static NAMED: AtomicU64 = AtomicU64::new(0);

/// A database in memory, by its name, which every connection of this process that opens it reaches: what one writes, another reads, under SQLite's locks, as on a file. It is SQLite's `memdb` VFS with a name that begins with `/`, which its release 3.36.0 gave (its release log, item 5: "The "memdb" VFS now allows the same in-memory database to be shared among multiple database connections in the same process as long as the database name begins with "/""). It holds at most 1 GiB, the `memdb` VFS's default bound, and a write past it fails as a full database does. It is made by its first connection, and lost once its last connection closes: a connection opened after that makes it anew, empty.
///
/// Each value names a database of its own, so two values of one process, such as two tests', are two databases, and a clone names the same one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedMemory {
    /// Its name: `/` and then a number that no other value of this process names.
    name: String,
}

impl SharedMemory {
    /// Makes a database in memory with a name of its own, and returns it with its first connection, which [`SharedMemory::open`] gives.
    ///
    /// # Errors
    ///
    /// As [`SharedMemory::open`] fails.
    pub fn made(busy: Duration) -> Result<(Self, Connection), Fault> {
        let number = NAMED.fetch_add(1, Ordering::Relaxed);
        let shared = Self {
            name: format!("/kinegraph-{number}"),
        };
        let connection = shared.open(busy)?;
        Ok((shared, connection))
    }

    /// Opens a further connection to the database, or makes it anew, empty, where its last connection has closed; the connection waits `busy` for a lock that another holds, and takes `foreign_keys = ON`, and each is read back. One connection waits on another only where the other holds a transaction open as it asks: where each transaction runs to its end before the thread that began it goes on, as each call of an adapter's does, the connections of one thread never wait on each other.
    ///
    /// # Errors
    ///
    /// [`Fault::Unsettled`] where a setting reads back as another value, and [`Fault::Failed`] where SQLite fails.
    pub fn open(&self, busy: Duration) -> Result<Connection, Fault> {
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection = Connection::open_with_flags_and_vfs(&self.name, flags, c"memdb")
            .map_err(|error| fault(&error))?;
        let milliseconds = i32::try_from(busy.as_millis()).unwrap_or(i32::MAX);
        connection
            .pragma_update(None, "busy_timeout", milliseconds)
            .map_err(|error| fault(&error))?;
        held(
            "busy_timeout",
            &value(&connection, "busy_timeout")?,
            &milliseconds.to_string(),
        )?;
        keys(&connection)?;
        Ok(connection)
    }
}
