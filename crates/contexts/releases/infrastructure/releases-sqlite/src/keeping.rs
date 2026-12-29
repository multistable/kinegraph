// SPDX-License-Identifier: Apache-2.0
//! What the adapter writes: a deployment, whole, in one transaction that takes the write lock at its start, over the number that it was judged against.

use std::num::NonZeroU32;

use access::Space;
use deployments::Kept;
use graphs::WorkflowName;
use kept_deployments::{Deployment, NotKept, NotRead};
use releases::{Change, Differs};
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

/// Returns what a keep answers where the store did not serve it, or what it reads was not read, as `not_read` says.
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
    made(&writing, space, number, deployment)?;
    for made in &deployment.live {
        made_live(&writing, space, made)?;
    }
    for change in &deployment.changes {
        changed(&writing, space, number, change)?;
    }
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(number))
}

/// Keeps `made` in `space` where it is not kept yet, with its manifests in their places, and makes it its workflow's live revision.
///
/// A revision kept already is left as it is: `ON CONFLICT DO NOTHING` passes over the row of its key alone, where `INSERT OR IGNORE` would pass over a row that a `CHECK` refuses as well.
fn made_live(writing: &Transaction<'_>, space: &Space, made: &Kept) -> Result<(), NotRead> {
    let key = params![space.as_str(), made.workflow.as_str(), made.digest.as_str()];
    let added = writing
        .execute(
            "INSERT INTO releases_revisions (space, workflow, digest, document) \
             VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
            params![
                space.as_str(),
                made.workflow.as_str(),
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
                        made.workflow.as_str(),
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

/// Keeps who made the deployment numbered `number`, when, whether it pruned, its labels and its evidence.
fn made(
    writing: &Transaction<'_>,
    space: &Space,
    number: NonZeroU32,
    deployment: &Deployment,
) -> Result<(), NotRead> {
    let key = (space.as_str(), number.get());
    writing
        .execute(
            "INSERT INTO releases_made (space, number, made_by, made_at, prune) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                key.0,
                key.1,
                deployment.made_by,
                deployment.made_at.to_string(),
                i64::from(deployment.prune)
            ],
        )
        .map_err(|error| failed(&error))?;
    for (name, text) in deployment.labels.as_map() {
        writing
            .execute(
                "INSERT INTO releases_labels (space, number, name, text) VALUES (?1, ?2, ?3, ?4)",
                params![key.0, key.1, name.as_str(), text],
            )
            .map_err(|error| failed(&error))?;
    }
    if let Some(evidence) = &deployment.evidence {
        let text = serde_json::to_string(evidence).map_err(|_| NotRead::Unavailable)?;
        writing
            .execute(
                "INSERT INTO releases_evidence (space, number, evidence) VALUES (?1, ?2, ?3)",
                params![key.0, key.1, text],
            )
            .map_err(|error| failed(&error))?;
    }
    Ok(())
}

/// Keeps `change` of the deployment numbered `number`, with the revision live after it and what differs, where it has them; and, of a workflow retired, takes its live revision away.
fn changed(
    writing: &Transaction<'_>,
    space: &Space,
    number: NonZeroU32,
    change: &Change,
) -> Result<(), NotRead> {
    let (word, workflow, revision, differs) = match change {
        Change::Added { workflow, revision } => ("added", workflow, Some(revision), None),
        Change::Retired { workflow } => ("retired", workflow, None, None),
        Change::Changed {
            workflow,
            revision,
            differs,
        } => ("changed", workflow, Some(revision), Some(differs)),
    };
    writing
        .execute(
            "INSERT INTO releases_changes (space, number, workflow, change) \
             VALUES (?1, ?2, ?3, ?4)",
            params![space.as_str(), number.get(), workflow.as_str(), word],
        )
        .map_err(|error| failed(&error))?;
    match revision {
        Some(revision) => {
            writing
                .execute(
                    "INSERT INTO releases_changed_to (space, number, workflow, digest) \
                     VALUES (?1, ?2, ?3, ?4)",
                    params![
                        space.as_str(),
                        number.get(),
                        workflow.as_str(),
                        revision.as_str()
                    ],
                )
                .map_err(|error| failed(&error))?;
        }
        None => retire(writing, space, workflow)?,
    }
    if let Some(differs) = differs {
        for (list, names) in listed(differs) {
            for (place, name) in names.iter().enumerate() {
                let place = i64::try_from(place).map_err(|_| NotRead::Unavailable)?;
                writing
                    .execute(
                        "INSERT INTO releases_differs (space, number, workflow, list, place, name) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            space.as_str(),
                            number.get(),
                            workflow.as_str(),
                            list,
                            place,
                            name
                        ],
                    )
                    .map_err(|error| failed(&error))?;
            }
        }
    }
    Ok(())
}

/// Returns the three lists of what differs, each by its name, as texts.
fn listed(differs: &Differs) -> [(&'static str, Vec<&str>); 3] {
    [
        (
            "nodes",
            differs.nodes.iter().map(|name| name.0.as_str()).collect(),
        ),
        (
            "fields",
            differs.fields.iter().map(String::as_str).collect(),
        ),
        (
            "kinds",
            differs.kinds.iter().map(|kind| kind.0.as_str()).collect(),
        ),
    ]
}

/// Takes the live revision of `workflow` in `space` away, where it has one; its revisions stay kept.
fn retire(
    writing: &Transaction<'_>,
    space: &Space,
    workflow: &WorkflowName,
) -> Result<(), NotRead> {
    writing
        .execute(
            "DELETE FROM releases_live WHERE space = ?1 AND workflow = ?2",
            params![space.as_str(), workflow.as_str()],
        )
        .map_err(|error| failed(&error))?;
    Ok(())
}
