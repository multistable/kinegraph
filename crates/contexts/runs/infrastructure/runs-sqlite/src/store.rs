// SPDX-License-Identifier: Apache-2.0
//! The store's module: every statement of the tables of the records, the keys, the starts' `started` and the parts, the calls of the port that keeps the runs over them, and the functions over a transaction that a caller has begun, which the module of the local runner's own port calls in its one transaction of a call, so that no statement of that module names one of these tables.
//!
//! - [`record_written`]: the record's write, the parts and the number, made only where the run has not ended and the store holds the number that the write was made from, with what it came to, a [`Written`].
//! - [`run_ended`]: the run's end, its ended mark and the removal of its `started`, with what the local runner's own port kept of the run, which that module clears (local §5). Every way a run ends in the crate passes through it.
//! - [`first_occurrence`]: the run's first occurrence, its `started` and the instant of its start.
//! - [`run_of`]: the digest of the revision that the run runs, and whether it ended.
//! - [`live_runs`]: each run that has not ended, in every space, with the digest of its revision.
//!
//! Each takes a transaction and neither commits it nor rolls it back: the one that began it does. One that writes is to be begun with `sqlite::write`, so that what it reads stays as it read it until it commits.
//!
//! [`run_ended`] makes the one call from this module into the other: a run's end touches the tables of both, which is why one crate gives both ports over one connection. It also gives that module [`read_text`], the reader of a text that the format writes, which counts its nesting first.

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
use serde_json::Deserializer;
use serde_json::de::StrRead;
use sqlite::{Error, OptionalExtension, Transaction, params, unreadable};

pub(crate) use self::keeping::{start, whole, write};
pub(crate) use self::reading::{counted, ended_of, named, parts};

use self::keeping::{numbered, parts_kept};
use self::reading::held;

/// Returns how what SQLite answered as an error was not read: [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept, as [`sqlite::unreadable`] judges it, and [`NotRead::Unavailable`] for every other error, among them a key that is kept already, which SQLite refuses as a broken constraint.
pub(crate) fn failed(error: &Error) -> NotRead {
    if unreadable(error) {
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

/// What a record's write over an open transaction came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Written {
    /// The store held the number that the write was made from, the run had not ended, and the write is made.
    Made,
    /// The write was made from a record other than the one that the store holds, below it or above it, as the store's number says: nothing is written.
    OtherRecord,
    /// A write ended the run: nothing is written, since an ended record is never changed (record §8, R4).
    Ended,
}

/// Writes `parts` of the record of `run` in `space`, each where its `changed` is greater than the one held under its kind and its name, or where none is held, and makes the record's number the greater of the one held and `number`, where the run has not ended and the store holds `from` as the record's number; and answers what it came to. The ended mark is judged first, then the number: a run that has ended is [`Written::Ended`], whatever number the store holds, and one that holds another number than `from` is [`Written::OtherRecord`]; neither writes anything.
///
/// The run's end is [`run_ended`]'s alone. Under the local runner's own port, each write is `from` with no part, or `from + 1` with each part changed at it, so the ordered rule and that port's law keep the same parts.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where no run of that id is kept in the space, since a live run with no record is a fault, or where the record's number or ended mark cannot be read back; [`NotRead::Unavailable`] where `number` or a part's `changed` is past 2⁶³ − 1, or where SQLite fails otherwise. The transaction then holds what was written before the error, and its caller rolls it back.
pub(crate) fn record_written(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
    from: NonZeroU64,
    number: NonZeroU64,
    parts: &[PartText],
) -> Result<Written, NotRead> {
    let Some((held, ended)) = held(writing, space, run)? else {
        return Err(NotRead::Unreadable);
    };
    if ended {
        return Ok(Written::Ended);
    }
    if held != from {
        return Ok(Written::OtherRecord);
    }
    parts_kept(writing, space, run, parts)?;
    numbered(writing, space, run, number)?;
    Ok(Written::Made)
}

/// Marks `run` in `space` ended, and takes away its start's `started` with the instant of its start and what the local runner's own port kept of it to go on from ([`crate::live::cleared`]), so that nothing that the run goes on from outlives it (local §5, record §5); the start's key stays, and so do its attempts' keys and marks.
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
    crate::live::cleared(writing, space, run)
}

/// Returns the first occurrence of `run` in `space`: the `started` that its start was judged to, and the instant at which the start was taken; or none where no run of that id is kept in the space, or where it ended, which took them away.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where the `started` is not an occurrence as the format writes one, or the instant not an instant; [`NotRead::Unavailable`] where SQLite fails otherwise.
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
        let started = read_text(&started, Deserializer::into_iter::<Occurrence>)
            .ok_or(NotRead::Unreadable)?;
        let at = at.parse().map_err(|_| NotRead::Unreadable)?;
        Ok((started, at))
    })
    .transpose()
}

/// Returns the value that `text` writes, an occurrence or an attempt, read by `values` as a stream of values of its type (`Deserializer::into_iter`), or none where it is not one such value as the format writes it.
///
/// An occurrence, such as a `started` or a settlement, and an attempt hold values that may nest as deep as a value may (bounds §1), and their own object is one level more, past the 128 that `serde_json` reads by its default. So the text's nesting is counted first, and one that nests past [`nesting::DEEPEST`] is none; the rest is read with no limit of `serde_json`'s own, as `Line::read` reads a line.
pub(crate) fn read_text<'a, T, E, Values>(
    text: &'a str,
    values: impl FnOnce(Deserializer<StrRead<'a>>) -> Values,
) -> Option<T>
where
    Values: Iterator<Item = Result<T, E>>,
{
    if nesting::past(text.as_bytes(), nesting::DEEPEST).is_some() {
        return None;
    }
    let mut reader = Deserializer::from_str(text);
    reader.disable_recursion_limit();
    let mut read = values(reader);
    let value = read.next()?.ok()?;
    read.next().is_none().then_some(value)
}

/// Returns the digest of the revision that `run` in `space` runs, and whether a write ended it; or none where no run of that id is kept in the space.
///
/// # Errors
///
/// [`NotRead::Unreadable`] where the digest is not of deployments §1's form or the ended mark is neither 0 nor 1; [`NotRead::Unavailable`] where SQLite fails otherwise.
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

/// Returns each run that has not ended, in every space, in the order of their spaces and then of their ids, each compared byte by byte as SQLite's `BINARY` collation compares texts, with the digest of the revision that it runs: a run whose record is `pending` among them (local §6).
///
/// # Errors
///
/// [`NotRead::Unreadable`] where a space is not written as a space is, or a digest is not of deployments §1's form; [`NotRead::Unavailable`] where SQLite fails otherwise.
pub(crate) fn live_runs(reading: &Transaction<'_>) -> Result<Vec<(Space, RunId, Digest)>, NotRead> {
    let mut statement = reading
        .prepare("SELECT space, run, digest FROM runs_records WHERE ended = 0 ORDER BY space, run")
        .map_err(|error| failed(&error))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| failed(&error))?;
    rows.map(|row| {
        let (space, run, digest) = row.map_err(|error| failed(&error))?;
        let space = space.parse().map_err(|_| NotRead::Unreadable)?;
        let digest = digest.parse().map_err(|_| NotRead::Unreadable)?;
        Ok((space, RunId(run), digest))
    })
    .collect()
}
