// SPDX-License-Identifier: Apache-2.0
//! What the adapter writes: a deployment, in one transaction that takes the write lock at its start, over the number that it was judged against.

use std::num::NonZeroU32;

use access::Space;
use deployments::Kept;
use graphs::WorkflowName;
use kept_deployments::{Deployment, NotKept, NotRead};
use sqlite::{Connection, Transaction, params, write};

use crate::reading::{failed, last};

/// Keeps `deployment` in `space`, all of it or none of it, and returns its number.
///
/// The transaction takes the write lock before it reads the space's last number, so no other connection keeps a deployment between that read and this one's write.
pub(crate) fn keep(
    connection: &mut Connection,
    space: &Space,
    deployment: &Deployment,
) -> Result<NonZeroU32, NotKept> {
    kept(connection, space, deployment).unwrap_or_else(|not_read| Err(not_kept(not_read)))
}

/// Returns why a deployment is not kept, where what the keep reads was not read as `not_read` says.
pub(crate) const fn not_kept(not_read: NotRead) -> NotKept {
    match not_read {
        NotRead::Unavailable => NotKept::Unavailable,
        NotRead::Unreadable => NotKept::Unreadable,
    }
}

/// Keeps `deployment` in `space`, or returns [`NotKept::Moved`], or [`NotRead`] where what the keep reads cannot be read back as it was kept, or SQLite fails the keep otherwise; a transaction that is not committed rolls back as it is dropped.
fn kept(
    connection: &mut Connection,
    space: &Space,
    deployment: &Deployment,
) -> Result<Result<NonZeroU32, NotKept>, NotRead> {
    let writing = write(connection).map_err(|error| failed(&error))?;
    let last = last(&writing, space)?;
    if last != deployment.after {
        return Ok(Err(NotKept::Moved));
    }
    let number = last
        .map_or(Some(NonZeroU32::MIN), |last| last.checked_add(1))
        .ok_or(NotRead::Unavailable)?;
    writing
        .execute(
            "INSERT INTO releases_deployments (space, number) VALUES (?1, ?2)",
            params![space.as_str(), number.get()],
        )
        .map_err(|error| failed(&error))?;
    for made in &deployment.live {
        made_live(&writing, space, made)?;
    }
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(number))
}

/// Keeps `made` in `space` where it is not kept yet, with its manifests in their places, and makes it its workflow's live revision.
///
/// A revision kept already is left as it is: `ON CONFLICT DO NOTHING` passes over the row of its key alone, where `INSERT OR IGNORE` would pass over a row that a `CHECK` refuses as well.
///
/// The workflow's name is held to its form before anything of `made` is written, and is [`NotRead::Unavailable`] where it is not of it, since the reads refuse such a name: so the adapter writes no row that its own reads refuse, and the keep's transaction, not committed, keeps nothing.
fn made_live(writing: &Transaction<'_>, space: &Space, made: &Kept) -> Result<(), NotRead> {
    let workflow = WorkflowName::written(made.workflow.as_str()).ok_or(NotRead::Unavailable)?;
    let key = params![space.as_str(), workflow.as_str(), made.digest.as_str()];
    let added = writing
        .execute(
            "INSERT INTO releases_revisions (space, workflow, digest, document) \
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
            params![
                space.as_str(),
                workflow.as_str(),
                made.digest.as_str(),
                made.document
            ],
        )
        .map_err(|error| failed(&error))?;
    if added == 1 {
        for (place, manifest) in made.manifests.iter().enumerate() {
            let place = i64::try_from(place).map_err(|_| NotRead::Unavailable)?;
            writing
                .execute(
                    "INSERT INTO releases_manifests (space, workflow, digest, place, manifest) \
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        space.as_str(),
                        workflow.as_str(),
                        made.digest.as_str(),
                        place,
                        manifest
                    ],
                )
                .map_err(|error| failed(&error))?;
        }
    }
    writing
        .execute(
            "INSERT INTO releases_live (space, workflow, digest) VALUES (?1, ?2, ?3) \
             ON CONFLICT (space, workflow) DO UPDATE SET digest = excluded.digest",
            key,
        )
        .map_err(|error| failed(&error))?;
    Ok(())
}
