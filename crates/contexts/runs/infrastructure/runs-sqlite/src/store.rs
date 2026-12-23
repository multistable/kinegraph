// SPDX-License-Identifier: Apache-2.0
//! The store's module: every statement of runs' four tables, the port's calls over them, and the four functions over a transaction that a caller has begun, which the module of the local runner's own port calls in its one transaction of a step, so that no statement of that module names one of these tables (the ruling on the local runner's port, item 6).
//!
//! - [`record_written`]: the record's write, the parts and the number, made only where the store holds the number that the write was made from, and said so.
//! - [`run_ended`]: the run's end, its ended mark and the removal of its `started`.
//! - [`first_occurrence`]: the run's first occurrence, its `started` and the instant of its start.
//! - [`run_of`]: the digest of the revision that the run runs, and whether it ended.
//!
//! Each takes a transaction and neither commits it nor rolls it back: the one that began it does. One that writes is to be begun with `sqlite::write`, so that what it reads stays as it read it until it commits.

mod keeping;
mod reading;
#[cfg(test)]
mod tests;

use std::num::NonZeroU64;

use access::Space;
use graphs::Digest;
use kept_runs::{NotKept, NotRead};
use runs::record::PartText;
use runs::{Instant, Occurrence, RunId};
use sqlite::{Error, ErrorCode, OptionalExtension, Transaction, params};

pub(crate) use self::keeping::{start, write};
pub(crate) use self::reading::{named, parts};

use self::keeping::{numbered, parts_kept};
use self::reading::{ended_of, held};

/// SQLite's own code of an error that no other code names, `SQLITE_ERROR` with no extended code: the code with which SQLite refuses a statement that names a table or a column that is not there, whether it meets it as the statement is made or as it is made again at a step.
const NO_SUCH: i32 = 1;

/// Returns how what SQLite answered as an error was not read: [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept, and [`NotRead::Unavailable`] for every other error.
///
/// What the database holds cannot be read back where a value is not of the type asked for, by the two errors that the module's statements reach: a text that is not UTF-8 ([`Error::Utf8Error`]), and a value of another type than its column's, which a table made again with no types holds ([`Error::InvalidColumnType`]); where SQLite cannot make a statement because a table or a column that the move made is not there, which it answers with its code of an error that no other code names, since the module's statements are fixed and name only what the move made: the driver hands that code over as [`Error::SqlInputError`] where SQLite names a place in the statement, as for a column, and as [`Error::SqliteFailure`] otherwise, so the code is read from both; and where a page is damaged or the file is no database ([`ErrorCode::DatabaseCorrupt`], [`ErrorCode::NotADatabase`]). A key that is kept already, which SQLite refuses as a broken constraint, is unavailable, as releases' adapter reads it.
pub(crate) fn failed(error: &Error) -> NotRead {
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
    if value || held {
        NotRead::Unreadable
    } else {
        NotRead::Unavailable
    }
}

/// Returns why a start or a write is not kept, where what it reads was not read as `not_read` says.
pub(crate) const fn not_kept(not_read: NotRead) -> NotKept {
    match not_read {
        NotRead::Unavailable => NotKept::Unavailable,
        NotRead::Unreadable => NotKept::Unreadable,
    }
}

/// Writes `parts` of the record of `run` in `space`, each where its `changed` is greater than the one held under its kind and its name, or where none is held, and makes the record's number `number`, where the store holds `from` as the record's number; and returns whether it held it. Where it holds another, nothing is written.
///
/// It reads no `ends`: the run's end is [`run_ended`]'s alone. Under the local runner's own port, each write is `from` with no part, or `from + 1` with each part changed at it, so the ordered rule and that port's law keep the same parts.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where no run of that id is kept in the space, since a live run with no record is a fault, or where the record's number or ended mark cannot be read back; [`NotRead::Unavailable`] where `number` or a part's `changed` is past 2⁶³ − 1, or where SQLite fails otherwise. The transaction then holds what was written before the error, and its caller rolls it back.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the module of the local runner's own port calls it, in its one transaction of a step"
    )
)]
pub(crate) fn record_written(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
    from: NonZeroU64,
    number: NonZeroU64,
    parts: &[PartText],
) -> Result<bool, NotRead> {
    let Some((held, _)) = held(writing, space, run)? else {
        return Err(NotRead::Unreadable);
    };
    if held != from {
        return Ok(false);
    }
    parts_kept(writing, space, run, parts)?;
    numbered(writing, space, run, number)?;
    Ok(true)
}

/// Marks `run` in `space` ended, and takes away its start's `started` with the instant of its start, so that nothing that the run goes on from outlives it (local §5, record §4); the start's key stays.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where no run of that id is kept in the space; [`NotRead::Unavailable`] where SQLite fails otherwise.
pub(crate) fn run_ended(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
) -> Result<(), NotRead> {
    let key = params![space.as_str(), run.0];
    let marked = writing
        .execute(
            "UPDATE runs_records SET ended = 1 WHERE space = ?1 AND run = ?2",
            key,
        )
        .map_err(|error| failed(&error))?;
    if marked == 0 {
        return Err(NotRead::Unreadable);
    }
    writing
        .execute(
            "DELETE FROM runs_started WHERE space = ?1 AND run = ?2",
            key,
        )
        .map_err(|error| failed(&error))?;
    Ok(())
}

/// Returns the first occurrence of `run` in `space`: the `started` that its start was judged to, and the instant at which the start was taken; or none where no run of that id is kept in the space, or where it ended, which took them away.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where the `started` is not an occurrence as the format writes one, or the instant not an instant; [`NotRead::Unavailable`] where SQLite fails otherwise.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the module of the local runner's own port calls it, as it goes on from a run"
    )
)]
pub(crate) fn first_occurrence(
    reading: &Transaction<'_>,
    space: &Space,
    run: &RunId,
) -> Result<Option<(Occurrence, Instant)>, NotRead> {
    let row: Option<(String, String)> = reading
        .query_row(
            "SELECT started, at FROM runs_started WHERE space = ?1 AND run = ?2",
            params![space.as_str(), run.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    row.map(|(started, at)| {
        let started = serde_json::from_str(&started).map_err(|_| NotRead::Unreadable)?;
        let at = at.parse().map_err(|_| NotRead::Unreadable)?;
        Ok((started, at))
    })
    .transpose()
}

/// Returns the digest of the revision that `run` in `space` runs, and whether a write ended it; or none where no run of that id is kept in the space.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where the digest is not of deployments §1's form or the ended mark is neither 0 nor 1; [`NotRead::Unavailable`] where SQLite fails otherwise.
#[cfg_attr(
    not(test),
    expect(
        dead_code,
        reason = "the module of the local runner's own port calls it, for a live run"
    )
)]
pub(crate) fn run_of(
    reading: &Transaction<'_>,
    space: &Space,
    run: &RunId,
) -> Result<Option<(Digest, bool)>, NotRead> {
    let row: Option<(String, i64)> = reading
        .query_row(
            "SELECT digest, ended FROM runs_records WHERE space = ?1 AND run = ?2",
            params![space.as_str(), run.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    row.map(|(digest, ended)| {
        let digest = digest.parse().map_err(|_| NotRead::Unreadable)?;
        Ok((digest, ended_of(ended)?))
    })
    .transpose()
}
