// SPDX-License-Identifier: Apache-2.0
//! What the module writes: a start, and a write of a record, each in one transaction that takes the write lock at its start; and the two statements that a write shares with the record's write over a caller's transaction, its parts and its number.

use std::num::NonZeroU64;

use access::Space;
use kept_runs::{Keep, KeptStart, NotKept, NotRead};
use runs::record::{PartText, RecordWrite};
use runs::{Occurrence, RunId};
use sqlite::{Connection, Transaction, params};

use super::reading::held;
use super::{failed, not_kept, run_ended};

/// Keeps `start` in `space`, all of it or none of it, or answers the run that its key names.
///
/// The transaction takes the write lock before it keeps the key, so no other connection keeps one between this one's finding that the key names no run and its keeping the start.
pub(crate) fn start(
    connection: &mut Connection,
    space: &Space,
    start: &KeptStart,
) -> Result<Keep, NotKept> {
    kept(connection, space, start).map_err(not_kept)
}

/// Writes `write` of the record of `run` in `space`, all of it or none of it, by the ordered write.
pub(crate) fn write(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
    write: &RecordWrite,
) -> Result<(), NotKept> {
    written(connection, space, run, write).unwrap_or_else(|not_read| Err(not_kept(not_read)))
}

/// Keeps `start` in `space`, or answers the run that its key names, or [`NotRead`] where what the start reads cannot be read back as it was kept, or SQLite fails the start otherwise; a transaction that is not committed rolls back as it is dropped.
///
/// The transaction takes the write lock at its start. The key is kept first, by one `INSERT … ON CONFLICT DO NOTHING`, which makes finding the run that the key names and keeping the start one step: of two starts with one key, the second finds the first's run. Its reference to the run is checked as the transaction commits: so a start whose key names a run is answered with it, though its own run's id be kept already, and one whose run's id alone is kept already is refused by `runs_records`' key, as SQLite's broken constraint, which is unavailable.
fn kept(connection: &mut Connection, space: &Space, start: &KeptStart) -> Result<Keep, NotRead> {
    let writing = sqlite::write(connection).map_err(|error| failed(&error))?;
    if let Some(key) = &start.key {
        let at = params![space.as_str(), start.workflow.as_str(), key.as_str()];
        let added = writing
            .execute(
                "INSERT INTO runs_keys (space, workflow, key, run) VALUES (?1, ?2, ?3, ?4) \
                 ON CONFLICT (space, workflow, key) DO NOTHING",
                params![
                    space.as_str(),
                    start.workflow.as_str(),
                    key.as_str(),
                    start.started.run.0
                ],
            )
            .map_err(|error| failed(&error))?;
        if added == 0 {
            let named: String = writing
                .query_row(
                    "SELECT run FROM runs_keys WHERE space = ?1 AND workflow = ?2 AND key = ?3",
                    at,
                    |row| row.get(0),
                )
                .map_err(|error| failed(&error))?;
            return Ok(Keep::Named(RunId(named)));
        }
    }
    writing
        .execute(
            "INSERT INTO runs_records (space, run, digest, number, ended) \
             VALUES (?1, ?2, ?3, ?4, 0)",
            params![
                space.as_str(),
                start.started.run.0,
                start.revision.as_str(),
                whole(start.record.number)?
            ],
        )
        .map_err(|error| failed(&error))?;
    let started = serde_json::to_string(&Occurrence::Started(start.started.clone()))
        .map_err(|_| NotRead::Unavailable)?;
    writing
        .execute(
            "INSERT INTO runs_started (space, run, started, at) VALUES (?1, ?2, ?3, ?4)",
            params![
                space.as_str(),
                start.started.run.0,
                started,
                start.at.to_string()
            ],
        )
        .map_err(|error| failed(&error))?;
    parts_kept(&writing, space, &start.started.run, &start.record.parts)?;
    if start.record.ends {
        run_ended(&writing, space, &start.started.run)?;
    }
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Keep::Kept)
}

/// Writes `write` of `run` in `space` where its number is greater than the record's, and else changes nothing, or returns [`NotKept::NoRun`] or [`NotKept::Ended`], or [`NotRead`] where what the write reads cannot be read back as it was kept, or SQLite fails the write otherwise; a transaction that is not committed rolls back as it is dropped.
///
/// The transaction takes the write lock before it reads the record's number and ended mark, so no other connection writes between that read and this one's write.
fn written(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
    write: &RecordWrite,
) -> Result<Result<(), NotKept>, NotRead> {
    let writing = sqlite::write(connection).map_err(|error| failed(&error))?;
    let Some((number, ended)) = held(&writing, space, run)? else {
        return Ok(Err(NotKept::NoRun));
    };
    if write.number <= number {
        return Ok(Ok(()));
    }
    if ended {
        return Ok(Err(NotKept::Ended));
    }
    parts_kept(&writing, space, run, &write.parts)?;
    numbered(&writing, space, run, write.number)?;
    if write.ends {
        run_ended(&writing, space, run)?;
    }
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(()))
}

/// Keeps each of `parts` of the record of `run` in `space` where its `changed` is greater than the one held under its kind and its name, or where none is held, with its place and its text: one statement, made once and run for each part.
///
/// # Errors
///
/// [`NotRead::Unavailable`] where a part's `changed` is past 2⁶³ − 1, and what [`failed`] says of an error of SQLite's.
pub(super) fn parts_kept(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
    parts: &[PartText],
) -> Result<(), NotRead> {
    if parts.is_empty() {
        return Ok(());
    }
    let mut statement = writing
        .prepare(
            "INSERT INTO runs_parts (space, run, kind, name, place, changed, text) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
             ON CONFLICT (space, run, kind, name) DO UPDATE SET \
             place = excluded.place, changed = excluded.changed, text = excluded.text \
             WHERE excluded.changed > runs_parts.changed",
        )
        .map_err(|error| failed(&error))?;
    for part in parts {
        statement
            .execute(params![
                space.as_str(),
                run.0,
                part.kind.as_str(),
                part.name,
                part.place,
                whole(part.changed)?,
                part.text
            ])
            .map_err(|error| failed(&error))?;
    }
    Ok(())
}

/// Makes the number of the record of `run` in `space` the greater of the one held and `number`.
///
/// # Errors
///
/// [`NotRead::Unavailable`] where `number` is past 2⁶³ − 1, and what [`failed`] says of an error of SQLite's.
pub(super) fn numbered(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
    number: NonZeroU64,
) -> Result<(), NotRead> {
    writing
        .execute(
            "UPDATE runs_records SET number = max(number, ?3) WHERE space = ?1 AND run = ?2",
            params![space.as_str(), run.0, whole(number)?],
        )
        .map_err(|error| failed(&error))?;
    Ok(())
}

/// Returns `number` as SQLite keeps a whole number, or [`NotRead::Unavailable`] where it is past 2⁶³ − 1, which SQLite's whole numbers do not reach.
pub(crate) fn whole(number: NonZeroU64) -> Result<i64, NotRead> {
    i64::try_from(number.get()).map_err(|_| NotRead::Unavailable)
}
