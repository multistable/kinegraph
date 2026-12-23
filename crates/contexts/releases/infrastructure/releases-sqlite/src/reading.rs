// SPDX-License-Identifier: Apache-2.0
//! What the adapter reads: what is live in a space, its revisions asked for, its workflows, and the spaces in which something was deployed, each row read as the port's type, or answered as [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept; and [`NotRead::Unavailable`] where SQLite fails the call otherwise.

use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::{LiveKept, NotRead};
use releases::Workflow;
use sqlite::{Connection, Error, ErrorCode, OptionalExtension, params, read};

/// SQLite's own code of an error that no other code names, `SQLITE_ERROR` with no extended code: the code with which SQLite refuses a statement that names a table or a column that is not there, whether it meets it as the statement is made or as it is made again at a step.
const NO_SUCH: i32 = 1;

/// Returns how what SQLite answered as an error was not read: [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept, and [`NotRead::Unavailable`] for every other error.
///
/// What the database holds cannot be read back where a value is not of the type asked for, by the two errors that the adapter's statements reach: a text that is not UTF-8 ([`Error::Utf8Error`]), and a value of another type than its column's, which a table made again with no types holds ([`Error::InvalidColumnType`]); where SQLite cannot make a statement because a table or a column that the move made is not there, which it answers with its code of an error that no other code names, since the adapter's statements are fixed and name only what the move made: the driver hands that code over as [`Error::SqlInputError`] where SQLite names a place in the statement, as for a column, and as [`Error::SqliteFailure`] otherwise, so the code is read from both; and where a page is damaged or the file is no database ([`ErrorCode::DatabaseCorrupt`], [`ErrorCode::NotADatabase`]).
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

/// Returns what is live in `space`, read in one transaction.
pub(crate) fn live(connection: &mut Connection, space: &Space) -> Result<LiveKept, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let last = last(&reading, space)?;
    let live = {
        let mut statement = reading
            .prepare(
                "SELECT workflow, digest FROM releases_live WHERE space = ?1 ORDER BY workflow",
            )
            .map_err(|error| failed(&error))?;
        let rows = statement
            .query_map(params![space.as_str()], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
            .map_err(|error| failed(&error))?;
        rows.collect::<Result<Vec<(String, String)>, Error>>()
            .map_err(|error| failed(&error))?
    };
    let mut revisions = Vec::with_capacity(live.len());
    for (workflow, digest) in live {
        let digest = digest_of(&digest)?;
        let workflow = WorkflowName::written(&workflow).ok_or(NotRead::Unreadable)?;
        let kept = revision(&reading, space, workflow, digest)?;
        revisions.push(kept.ok_or(NotRead::Unreadable)?);
    }
    Ok(LiveKept { last, revisions })
}

/// Returns the revision kept in `space` of each workflow of `asked` under the digest beside it, leaving out each that is not kept, read in one transaction.
pub(crate) fn revisions(
    connection: &mut Connection,
    space: &Space,
    asked: &BTreeSet<(WorkflowName, Digest)>,
) -> Result<Vec<Kept>, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let mut found = Vec::with_capacity(asked.len());
    for (workflow, digest) in asked {
        if let Some(kept) = revision(&reading, space, workflow.clone(), digest.clone())? {
            found.push(kept);
        }
    }
    Ok(found)
}

/// Returns the workflows of `space` past `after`, in the order of their names, at most `limit` of them.
pub(crate) fn workflows(
    connection: &Connection,
    space: &Space,
    after: Option<&WorkflowName>,
    limit: NonZeroU8,
) -> Result<Vec<Workflow>, NotRead> {
    let mut statement = connection
        .prepare(
            "SELECT workflow, digest FROM releases_live \
             WHERE space = ?1 AND (?2 IS NULL OR workflow > ?2) \
             ORDER BY workflow LIMIT ?3",
        )
        .map_err(|error| failed(&error))?;
    let after = after.map(WorkflowName::as_str);
    let rows = statement
        .query_map(params![space.as_str(), after, limit.get()], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .map_err(|error| failed(&error))?;
    let rows = rows
        .collect::<Result<Vec<(String, String)>, Error>>()
        .map_err(|error| failed(&error))?;
    (rows.into_iter())
        .map(|(workflow, digest)| {
            Ok(Workflow {
                name: WorkflowName::written(&workflow).ok_or(NotRead::Unreadable)?,
                revision: Some(digest_of(&digest)?),
            })
        })
        .collect()
}

/// Returns each space in which a deployment was kept.
pub(crate) fn spaces(connection: &Connection) -> Result<BTreeSet<Space>, NotRead> {
    let mut statement = connection
        .prepare("SELECT DISTINCT space FROM releases_deployments")
        .map_err(|error| failed(&error))?;
    let rows = statement
        .query_map([], |row| row.get(0))
        .map_err(|error| failed(&error))?;
    let rows = rows
        .collect::<Result<Vec<String>, Error>>()
        .map_err(|error| failed(&error))?;
    (rows.iter())
        .map(|space| space.parse().map_err(|_| NotRead::Unreadable))
        .collect()
}

/// Returns the number of the last deployment kept in `space`, or none where none was.
pub(crate) fn last(connection: &Connection, space: &Space) -> Result<Option<NonZeroU32>, NotRead> {
    let greatest: Option<i64> = connection
        .query_row(
            "SELECT max(number) FROM releases_deployments WHERE space = ?1",
            params![space.as_str()],
            |row| row.get(0),
        )
        .map_err(|error| failed(&error))?;
    greatest
        .map(|number| {
            (u32::try_from(number).ok())
                .and_then(NonZeroU32::new)
                .ok_or(NotRead::Unreadable)
        })
        .transpose()
}

/// Returns the revision kept in `space` of `workflow` under `digest`, with its manifests in their places, or none where it is not kept.
///
/// The manifests are read in the order of their places, and are [`NotRead::Unreadable`] where the places do not run from 0 with no gap, as the adapter writes them: a manifest there that the revision was not kept with, or one gone, would change the texts that it reads back.
fn revision(
    connection: &Connection,
    space: &Space,
    workflow: WorkflowName,
    digest: Digest,
) -> Result<Option<Kept>, NotRead> {
    let key = params![space.as_str(), workflow.as_str(), digest.as_str()];
    let document: Option<String> = connection
        .query_row(
            "SELECT document FROM releases_revisions \
             WHERE space = ?1 AND workflow = ?2 AND digest = ?3",
            key,
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    let Some(document) = document else {
        return Ok(None);
    };
    let mut statement = connection
        .prepare(
            "SELECT place, manifest FROM releases_manifests \
             WHERE space = ?1 AND workflow = ?2 AND digest = ?3 ORDER BY place",
        )
        .map_err(|error| failed(&error))?;
    let placed = statement
        .query_map(key, |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|error| failed(&error))?
        .collect::<Result<Vec<(i64, String)>, Error>>()
        .map_err(|error| failed(&error))?;
    let manifests = (placed.into_iter().enumerate())
        .map(|(index, (place, manifest))| {
            (i64::try_from(index).ok() == Some(place))
                .then_some(manifest)
                .ok_or(NotRead::Unreadable)
        })
        .collect::<Result<Vec<String>, NotRead>>()?;
    Ok(Some(Kept {
        workflow,
        digest,
        document,
        manifests,
    }))
}

/// Returns the digest that `text` writes, or [`NotRead::Unreadable`] where it is not written as deployments §1 writes one.
fn digest_of(text: &str) -> Result<Digest, NotRead> {
    text.parse().map_err(|_| NotRead::Unreadable)
}
