// SPDX-License-Identifier: Apache-2.0
//! Why a database could not be opened, or its version read or moved, or a caller's transaction failed where the caller answers it as an opening's fault: a closed set of cases in SQLite's terms, so that a caller tells each apart by its case.

use rusqlite::{Error, ErrorCode, ffi};

/// Why a database could not be opened, or its version read or moved, or a caller's transaction failed where the caller answers it as an opening's fault.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// No file is at the path, and the opening makes none.
    Missing,
    /// The file is missing, and the system refuses to make it, or a folder above it.
    Unmade,
    /// The file is there, and it is not a SQLite database, or SQLite finds it damaged.
    NotADatabase,
    /// The system refuses the file that is there, or a journal beside it: SQLite answers that permission is denied, that the database is read-only or that it cannot open a file, or fails to remove a journal; or an opening finds the file opened read-only, as the system lets it be read and not written. A reading or a writing that SQLite says has failed is `Failed`.
    Refused,
    /// Another connection held the database locked for longer than the busy time; or, as a file is switched to the write-ahead log, took its write lock again in the instant after this connection had waited for it.
    Busy,
    /// A setting that the connection was given reads back as another value, so the connection does not hold what a caller of this crate rests on.
    Unsettled {
        /// The setting, as SQLite's `PRAGMA` names it.
        setting: &'static str,
        /// The value that it read back, as SQLite writes it.
        found: String,
    },
    /// The database's version is below 0, which no move writes.
    BelowZero {
        /// The version found.
        found: i64,
    },
    /// The database's version is past the moves given: a later list of moves wrote it.
    Newer {
        /// The version found.
        found: u32,
        /// How many moves were given.
        moves: u32,
    },
    /// After a move, a row of `table` references no row, so the move was not made and the database stays at `at`. The row may have been there before the move: `PRAGMA foreign_key_check`, asked of the database as it stands, then lists it, and the database is moved no further until the row is mended.
    Dangling {
        /// The version at which the move was begun, which the database keeps.
        at: u32,
        /// The table, as SQLite's `PRAGMA foreign_key_check` names it.
        table: String,
    },
    /// A move was begun at version `at`, and SQLite, or the driver before it, refused it for what a statement of it says or for what the database holds, so the move was not made and the database stays at `at`. It covers what runs from the first statement of the move's text to its commit: the text, the check of references, the writing of the version and the commit. What SQLite fails there for another cause, as on a full disk, is the case that names that cause, as outside a move.
    Unmoved {
        /// The version at which the move was begun, which the database keeps.
        at: u32,
        /// What SQLite says, in its words.
        said: String,
    },
    /// SQLite failed for another cause, among them a lock that a statement of the same connection holds, which no wait frees.
    Failed {
        /// What SQLite says, in its words.
        said: String,
    },
}

/// Returns the fault that `error` is, where SQLite failed on a file that is there, or on a database in memory, outside a move, or in a move for a cause that `unmoved`, this crate's own judge of a refused move, does not take.
///
/// SQLite's failure to remove a file is [`Fault::Refused`], though it says it as a failed reading or writing: the file that it removes is a journal beside the database, as one that a stopped writer left, which the system lets no one remove where the database's folder may not be written.
///
/// A caller outside this crate is given it for an error of a transaction of its own that it answers as an opening's fault is answered, case by case: [`Fault::Busy`] where SQLite answers busy, as where the lock was not had within the busy time; [`Fault::NotADatabase`] where a page is damaged or the file is no database; [`Fault::Refused`] where SQLite answers that permission is denied, that the database is read-only or that it cannot open a file, and where it fails to remove a journal; and [`Fault::Failed`], with SQLite's words, for any other, among them a refused reading of the file, a table that is not there and a value of another type than the caller reads.
#[must_use]
pub fn fault(error: &Error) -> Fault {
    let code = error.sqlite_error_code();
    let removing = error.sqlite_error().map(|error| error.extended_code.get())
        == Some(ffi::SQLITE_IOERR_DELETE);
    if code == Some(ErrorCode::DatabaseBusy) {
        Fault::Busy
    } else if code.is_some_and(broken) {
        Fault::NotADatabase
    } else if code.is_some_and(|code| {
        matches!(
            code,
            ErrorCode::PermissionDenied | ErrorCode::ReadOnly | ErrorCode::CannotOpen
        )
    }) || removing
    {
        Fault::Refused
    } else {
        Fault::Failed {
            said: error.to_string(),
        }
    }
}

/// Returns whether SQLite's `code` says that a page of the database is damaged, or that the file is no database: the one list of the two codes, which [`fault`] judges as a file is opened, its version read or a move made, and in a transaction whose caller answers its error as an opening's, and [`unreadable`](crate::unreadable) inside any other transaction.
pub(crate) const fn broken(code: ErrorCode) -> bool {
    matches!(code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt)
}

/// Returns the fault that `error` is, where SQLite failed a move begun at version `at`: [`Fault::Unmoved`] where it refused the move for what a statement of it says or for what the database holds, and what [`fault`] answers otherwise.
///
/// SQLite refuses for what a statement says or the database holds with its plain error, a constraint, a mismatch of types, its authorizer's refusal, or a value too big. An error that carries no code of SQLite's is one too: the driver's own refusal of the text, or SQLite's plain error where it names a place in the text.
pub(crate) fn unmoved(error: &Error, at: u32) -> Fault {
    let stated = error.sqlite_error_code().is_none_or(|code| {
        matches!(
            code,
            ErrorCode::Unknown
                | ErrorCode::ConstraintViolation
                | ErrorCode::TypeMismatch
                | ErrorCode::AuthorizationForStatementDenied
                | ErrorCode::TooBig
        )
    });
    if stated {
        Fault::Unmoved {
            at,
            said: error.to_string(),
        }
    } else {
        fault(error)
    }
}

/// Returns nothing where `found`, the value of `setting` read back, is `wanted`; or that the connection is unsettled.
pub(crate) fn held(setting: &'static str, found: &str, wanted: &str) -> Result<(), Fault> {
    if found == wanted {
        Ok(())
    } else {
        Err(Fault::Unsettled {
            setting,
            found: found.to_owned(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Fault, held};

    /// A setting that reads back as another value than the one given makes the connection unsettled, and one that reads back as given passes.
    ///
    /// Scenario: `journal_mode` is read back as `delete` where `wal` was given, and as `wal`.
    ///
    /// Expected behavior:
    /// - the first is `Unsettled` with the setting and the value read;
    /// - the second passes.
    #[test]
    fn a_setting_read_back_as_another_value_is_unsettled() {
        assert_eq!(
            held("journal_mode", "delete", "wal"),
            Err(Fault::Unsettled {
                setting: "journal_mode",
                found: "delete".to_owned(),
            })
        );
        assert_eq!(held("journal_mode", "wal", "wal"), Ok(()));
    }
}
