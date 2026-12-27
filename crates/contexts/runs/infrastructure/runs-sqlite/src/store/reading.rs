// SPDX-License-Identifier: Apache-2.0
//! What the module reads: whether a run is kept at all, the run that a key names, a record whole or after a number, a record's number and ended mark, what a start was kept with, and the starts of pending runs, each row read as the port's type, or answered as [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept.

use std::num::NonZeroU64;

use access::Space;
use graphs::WorkflowName;
use kept_runs::{KeptParts, NotRead};
use kept_starts::{Pending, Written};
use runs::record::{PartKind, PartText};
use runs::{Occurrence, RunId, StartKey};
use sqlite::{Connection, Error, OptionalExtension, Transaction, params, read};

use super::{failed, first_occurrence, run_of};

/// Returns the run that `key` names among the starts of `workflow` kept in `space`, or none: one statement.
pub(crate) fn named(
    connection: &Connection,
    space: &Space,
    workflow: &WorkflowName,
    key: &StartKey,
) -> Result<Option<RunId>, NotRead> {
    let run: Option<String> = connection
        .query_row(
            "SELECT run FROM runs_keys WHERE space = ?1 AND workflow = ?2 AND key = ?3",
            params![space.as_str(), workflow.as_str(), key.as_str()],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    Ok(run.map(RunId))
}

/// Returns the record of `run` in `space`, or none where no run of that id is kept there: its number, and each part changed after `after`, in the order of their kinds, then of their places, then of their names, each compared byte by byte; read in one transaction, so as of one state of the database.
///
/// A part whose `changed` is below 1, which no write makes, is read whatever `after` is, so that it is answered as [`NotRead::Unreadable`] and not left out.
pub(crate) fn parts(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
    after: Option<NonZeroU64>,
) -> Result<Option<KeptParts>, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let number: Option<i64> = reading
        .query_row(
            "SELECT number FROM runs_records WHERE space = ?1 AND run = ?2",
            params![space.as_str(), run.0],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    let Some(number) = number.map(counted).transpose()? else {
        return Ok(None);
    };
    let after = after.map_or(0, NonZeroU64::get);
    if after >= number.get() {
        return Ok(Some(KeptParts {
            number,
            parts: Vec::new(),
        }));
    }
    let mut statement = reading
        .prepare(
            "SELECT kind, name, place, changed, text FROM runs_parts \
             WHERE space = ?1 AND run = ?2 AND (changed > ?3 OR changed < 1) \
             ORDER BY kind, place, name",
        )
        .map_err(|error| failed(&error))?;
    let rows = statement
        .query_map(
            params![
                space.as_str(),
                run.0,
                i64::try_from(after).unwrap_or(i64::MAX)
            ],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .map_err(|error| failed(&error))?
        .collect::<Result<Vec<(String, String, String, i64, String)>, Error>>()
        .map_err(|error| failed(&error))?;
    let parts = (rows.into_iter())
        .map(|(kind, name, place, changed, text)| {
            Ok(PartText {
                kind: PartKind::new(kind),
                name,
                place,
                changed: counted(changed)?,
                text,
            })
        })
        .collect::<Result<Vec<PartText>, NotRead>>()?;
    Ok(Some(KeptParts { number, parts }))
}

/// Returns what the start of `run` in `space` was kept with: its `started`, the instant at which it was taken, and its revision's digest; none where no run of that id is kept there, or where it ended: one transaction that reads one state of the database, the run's digest and ended mark, and, of a live run, its first occurrence.
///
/// A live run whose first occurrence is not there, or is not a `started`, is [`NotRead::Unreadable`], since every start keeps one and only its run's end takes it away.
pub(crate) fn start_written(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
) -> Result<Option<Written>, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let Some((revision, false)) = run_of(&reading, space, run)? else {
        return Ok(None);
    };
    let Some((Occurrence::Started(started), at)) = first_occurrence(&reading, space, run)? else {
        return Err(NotRead::Unreadable);
    };
    reading.commit().map_err(|error| failed(&error))?;
    Ok(Some(Written {
        started,
        at,
        revision,
    }))
}

/// Returns each start, of every space, whose run's record is numbered 1, in the order of [`Pending::order`]: one statement.
///
/// The statement reads `runs_started`, which holds a row for each run that has not ended and no other, as its outer loop, and each row's record by its key: SQLite never reorders the tables of a `LEFT JOIN`, and this one stays a `LEFT JOIN` since its `WHERE` keeps a start whose record is not there, so its left table stays outer and no record of a run that ended is read. It reads each start whose record is not there or is numbered 1 or below, so that a start with no record, or with a number that no write makes, is answered as [`NotRead::Unreadable`] and not left out; the one number it reads that counts is 1. An instant is kept as the format writes it, which is not of one width, so its text does not compare as the instant does: the rows are read whole and sorted by their instants here.
pub(crate) fn pending_starts(connection: &Connection) -> Result<Vec<Pending>, NotRead> {
    let mut statement = connection
        .prepare(
            "SELECT runs_started.space, runs_started.run, runs_started.at, runs_records.number \
             FROM runs_started LEFT JOIN runs_records \
             ON runs_records.space = runs_started.space AND runs_records.run = runs_started.run \
             WHERE runs_records.number IS NULL OR runs_records.number <= 1",
        )
        .map_err(|error| failed(&error))?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .map_err(|error| failed(&error))?
        .collect::<Result<Vec<(String, String, String, Option<i64>)>, Error>>()
        .map_err(|error| failed(&error))?;
    let mut pending = (rows.into_iter())
        .map(|(space, run, at, number)| {
            counted(number.ok_or(NotRead::Unreadable)?)?;
            Ok(Pending {
                space: space.parse().map_err(|_| NotRead::Unreadable)?,
                run: RunId(run),
                at: at.parse().map_err(|_| NotRead::Unreadable)?,
            })
        })
        .collect::<Result<Vec<Pending>, NotRead>>()?;
    pending.sort_by(|one, other| one.order().cmp(&other.order()));
    Ok(pending)
}

/// Returns the number of the record of `run` in `space`, and whether a write ended the run, or none where no run of that id is kept there.
pub(super) fn held(
    connection: &Connection,
    space: &Space,
    run: &RunId,
) -> Result<Option<(NonZeroU64, bool)>, NotRead> {
    let row: Option<(i64, i64)> = connection
        .query_row(
            "SELECT number, ended FROM runs_records WHERE space = ?1 AND run = ?2",
            params![space.as_str(), run.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    row.map(|(number, ended)| Ok((counted(number)?, ended_of(ended)?)))
        .transpose()
}

/// Returns whether a run or an attempt ended, by the mark that `ended` writes: 1 where it ended, 0 where it did not, and [`NotRead::Unreadable`] for any other.
pub(crate) const fn ended_of(ended: i64) -> Result<bool, NotRead> {
    match ended {
        0 => Ok(false),
        1 => Ok(true),
        i64::MIN..=-1 | 2..=i64::MAX => Err(NotRead::Unreadable),
    }
}

/// Returns the number that `number` writes, a record's, a part's `changed`, an occurrence's or the last given, or [`NotRead::Unreadable`] where it is below 1, as none is written.
pub(crate) fn counted(number: i64) -> Result<NonZeroU64, NotRead> {
    (u64::try_from(number).ok())
        .and_then(NonZeroU64::new)
        .ok_or(NotRead::Unreadable)
}

/// Returns whether `runs_records` is there and holds a row, a run ended or not: two statements, one where the table is not there, as in a store that runs' move has not reached.
pub(crate) fn keeps_a_run(reading: &Transaction<'_>) -> Result<bool, Error> {
    let there: bool = reading.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'runs_records')",
        [],
        |row| row.get(0),
    )?;
    if !there {
        return Ok(false);
    }
    reading.query_row("SELECT EXISTS (SELECT 1 FROM runs_records)", [], |row| {
        row.get(0)
    })
}
