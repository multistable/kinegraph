// SPDX-License-Identifier: Apache-2.0
//! What the module reads: the run that a key names, a record whole or after a number, and a record's number and ended mark, each row read as the port's type, or answered as [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept.

use std::num::NonZeroU64;

use access::Space;
use graphs::WorkflowName;
use kept_runs::{KeptParts, NotRead};
use runs::record::{PartKind, PartText};
use runs::{RunId, StartKey};
use sqlite::{Connection, Error, OptionalExtension, params, read};

use super::failed;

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
