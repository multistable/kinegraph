// SPDX-License-Identifier: Apache-2.0
//! Whether an error of SQLite's says that what a database holds cannot be read back as it was kept, which each adapter over SQLite answers as unreadable, and every other error as unavailable.

use rusqlite::{Error, ErrorCode};

/// SQLite's own code of an error that no other code names, `SQLITE_ERROR` with no extended code: the code with which SQLite refuses a statement that names a table or a column that is not there, whether it meets it as the statement is made or as it is made again at a step.
const NO_SUCH: i32 = 1;

/// Returns whether `error` says that what the database holds cannot be read back as it was kept; false where SQLite failed the call otherwise.
///
/// What the database holds cannot be read back where a value is not of the type asked for: a text that is not UTF-8 ([`Error::Utf8Error`]), and a value of another type than its column's, which a table made again with no types holds ([`Error::InvalidColumnType`]); where SQLite cannot make a statement because a table or a column that a move made is not there, which it answers with its code of an error that no other code names, since an adapter's statements are fixed and name only what its moves made: the driver hands that code over as [`Error::SqlInputError`] where SQLite names a place in the statement, as for a column, and as [`Error::SqliteFailure`] otherwise, so the code is read from both; and where a page is damaged or the file is no database ([`ErrorCode::DatabaseCorrupt`], [`ErrorCode::NotADatabase`]). Every other error is false: a key that is kept already, which SQLite refuses as a broken constraint, and a connection that waited its busy time for another's lock, among them.
#[must_use]
pub fn unreadable(error: &Error) -> bool {
    let value = matches!(error, Error::Utf8Error(..) | Error::InvalidColumnType(..));
    let said = if let Error::SqliteFailure(said, _)
    | Error::SqlInputError {
        error: said,
        msg: _,
        sql: _,
        offset: _,
    } = error
    {
        Some(said)
    } else {
        None
    };
    let held = said.is_some_and(|said| {
        matches!(
            said.code,
            ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase
        ) || (said.code == ErrorCode::Unknown && said.extended_code == NO_SUCH)
    });
    value || held
}
