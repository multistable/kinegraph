// SPDX-License-Identifier: Apache-2.0
//! What the adapter reads: what is live in a space, its revisions asked for, its workflows, the live revision of one workflow, a deployment by its number, and the spaces in which something was deployed, each row read as the port's type, or answered as [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept; and [`NotRead::Unavailable`] where SQLite fails the call otherwise.

use std::collections::BTreeSet;
use std::num::{NonZeroU8, NonZeroU32};

use std::collections::BTreeMap;

use access::Space;
use deployments::Kept;
use graphs::{Digest, Instant, KindAndVersion, Name, WorkflowName};
use kept_deployments::{LiveKept, NotRead};
use releases::{Change, Deployment, Differs, Labels, Workflow};
use serde_json::{Map, Value};
use sqlite::{Connection, Error, OptionalExtension, Transaction, params, read, unreadable};

/// Returns how what SQLite answered as an error was not read: [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept, as [`sqlite::unreadable`] judges it, and [`NotRead::Unavailable`] for every other error.
pub(crate) fn failed(error: &Error) -> NotRead {
    if unreadable(error) {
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

/// Returns the workflows of `space` past `after`, each that has a revision kept or a live one, with the digest of its live revision or none, in the order of their names, at most `limit` of them.
pub(crate) fn workflows(
    connection: &Connection,
    space: &Space,
    after: Option<&WorkflowName>,
    limit: NonZeroU8,
) -> Result<Vec<Workflow>, NotRead> {
    let mut statement = connection
        .prepare(
            "SELECT named.workflow, live.digest FROM ( \
                 SELECT workflow FROM releases_revisions WHERE space = ?1 \
                 UNION SELECT workflow FROM releases_live WHERE space = ?1 \
             ) AS named \
             LEFT JOIN releases_live AS live ON live.space = ?1 AND live.workflow = named.workflow \
             WHERE ?2 IS NULL OR named.workflow > ?2 \
             ORDER BY named.workflow LIMIT ?3",
        )
        .map_err(|error| failed(&error))?;
    let after = after.map(WorkflowName::as_str);
    let rows = statement
        .query_map(params![space.as_str(), after, limit.get()], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .map_err(|error| failed(&error))?;
    let rows = rows
        .collect::<Result<Vec<(String, Option<String>)>, Error>>()
        .map_err(|error| failed(&error))?;
    (rows.into_iter())
        .map(|(workflow, digest)| {
            Ok(Workflow {
                name: WorkflowName::written(&workflow).ok_or(NotRead::Unreadable)?,
                revision: digest.as_deref().map(digest_of).transpose()?,
            })
        })
        .collect()
}

/// Returns the digest of the live revision of `workflow` in `space`, or none where it has none, read in one statement by the key of the table of live revisions.
pub(crate) fn live_of(
    connection: &Connection,
    space: &Space,
    workflow: &WorkflowName,
) -> Result<Option<Digest>, NotRead> {
    let digest: Option<String> = connection
        .query_row(
            "SELECT digest FROM releases_live WHERE space = ?1 AND workflow = ?2",
            params![space.as_str(), workflow.as_str()],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    digest.as_deref().map(digest_of).transpose()
}

/// Returns the deployment numbered `number` in `space`, read whole in one transaction, or none where none of that number was kept with a record of who made it.
pub(crate) fn deployment(
    connection: &mut Connection,
    space: &Space,
    number: NonZeroU32,
) -> Result<Option<Deployment>, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let key = params![space.as_str(), number.get()];
    let made: Option<(String, String, i64)> = reading
        .query_row(
            "SELECT made_by, made_at, prune FROM releases_made WHERE space = ?1 AND number = ?2",
            key,
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    let Some((made_by, made_at, prune)) = made else {
        return Ok(None);
    };
    let made_at: Instant = made_at.parse().map_err(|_| NotRead::Unreadable)?;
    let prune = match prune {
        0 => false,
        1 => true,
        _ => return Err(NotRead::Unreadable),
    };
    let labels: Vec<(String, String)> = {
        let mut statement = reading
            .prepare(
                "SELECT name, text FROM releases_labels \
                 WHERE space = ?1 AND number = ?2 ORDER BY name",
            )
            .map_err(|error| failed(&error))?;
        let rows = statement
            .query_map(key, |row| Ok((row.get(0)?, row.get(1)?)))
            .map_err(|error| failed(&error))?;
        rows.collect::<Result<_, Error>>()
            .map_err(|error| failed(&error))?
    };
    let labels = (labels.into_iter())
        .map(|(name, text)| Ok((name.parse().map_err(|_| NotRead::Unreadable)?, text)))
        .collect::<Result<BTreeMap<_, _>, NotRead>>()?;
    let labels = Labels::new(labels).ok_or(NotRead::Unreadable)?;
    let evidence: Option<String> = reading
        .query_row(
            "SELECT evidence FROM releases_evidence WHERE space = ?1 AND number = ?2",
            key,
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    let evidence = (evidence.as_deref())
        .map(|text| {
            serde_json::from_str::<Map<String, Value>>(text).map_err(|_| NotRead::Unreadable)
        })
        .transpose()?;
    Ok(Some(Deployment {
        number,
        made_by,
        made_at,
        prune,
        labels,
        evidence,
        changes: changes(&reading, space, number)?,
    }))
}

/// Returns the changes of the deployment numbered `number` in `space`, in the order of their workflows' names, each with the revision live after it and what differs, where it has them.
fn changes(
    reading: &Transaction<'_>,
    space: &Space,
    number: NonZeroU32,
) -> Result<Vec<Change>, NotRead> {
    let changes: Vec<(String, String, Option<String>)> = {
        let mut statement = reading
            .prepare(
                "SELECT change.workflow, change.change, changed_to.digest \
                 FROM releases_changes AS change \
                 LEFT JOIN releases_changed_to AS changed_to \
                 ON changed_to.space = change.space AND changed_to.number = change.number \
                 AND changed_to.workflow = change.workflow \
                 WHERE change.space = ?1 AND change.number = ?2 ORDER BY change.workflow",
            )
            .map_err(|error| failed(&error))?;
        let rows = statement
            .query_map(params![space.as_str(), number.get()], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })
            .map_err(|error| failed(&error))?;
        rows.collect::<Result<_, Error>>()
            .map_err(|error| failed(&error))?
    };
    let mut differs = differs(reading, space, number)?;
    (changes.into_iter())
        .map(|(workflow, word, digest)| {
            let named = WorkflowName::written(&workflow).ok_or(NotRead::Unreadable)?;
            let revision = digest.as_deref().map(digest_of).transpose()?;
            let differs = differs.remove(&workflow);
            match (word.as_str(), revision, differs) {
                ("added", Some(revision), None) => Ok(Change::Added {
                    workflow: named,
                    revision,
                }),
                ("retired", None, None) => Ok(Change::Retired { workflow: named }),
                ("changed", Some(revision), differs) => Ok(Change::Changed {
                    workflow: named,
                    revision,
                    differs: differs.unwrap_or(Differs {
                        nodes: Vec::new(),
                        fields: Vec::new(),
                        kinds: Vec::new(),
                    }),
                }),
                _ => Err(NotRead::Unreadable),
            }
        })
        .collect()
}

/// Returns what differs in each change of the deployment numbered `number` in `space` that has a name of it, by the change's workflow, each list in the order of its places, which run from 0 with no gap.
fn differs(
    reading: &Transaction<'_>,
    space: &Space,
    number: NonZeroU32,
) -> Result<BTreeMap<String, Differs>, NotRead> {
    let rows: Vec<(String, String, i64, String)> = {
        let mut statement = reading
            .prepare(
                "SELECT workflow, list, place, name FROM releases_differs \
                 WHERE space = ?1 AND number = ?2 ORDER BY workflow, list, place",
            )
            .map_err(|error| failed(&error))?;
        let rows = statement
            .query_map(params![space.as_str(), number.get()], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })
            .map_err(|error| failed(&error))?;
        rows.collect::<Result<_, Error>>()
            .map_err(|error| failed(&error))?
    };
    let mut lists: BTreeMap<(String, String), Vec<(i64, String)>> = BTreeMap::new();
    for (workflow, list, place, name) in rows {
        lists
            .entry((workflow, list))
            .or_default()
            .push((place, name));
    }
    let mut differs: BTreeMap<String, Differs> = BTreeMap::new();
    for ((workflow, list), placed) in lists {
        let names = (placed.into_iter().enumerate())
            .map(|(index, (place, name))| {
                (i64::try_from(index).ok() == Some(place))
                    .then_some(name)
                    .ok_or(NotRead::Unreadable)
            })
            .collect::<Result<Vec<String>, NotRead>>()?;
        let of = differs.entry(workflow).or_insert_with(|| Differs {
            nodes: Vec::new(),
            fields: Vec::new(),
            kinds: Vec::new(),
        });
        match list.as_str() {
            "nodes" => {
                of.nodes = (names.iter())
                    .map(|name| Name::written(name).ok_or(NotRead::Unreadable))
                    .collect::<Result<_, _>>()?;
            }
            "fields" => of.fields = names,
            "kinds" => {
                of.kinds = (names.iter())
                    .map(|kind| KindAndVersion::written(kind).ok_or(NotRead::Unreadable))
                    .collect::<Result<_, _>>()?;
            }
            _ => return Err(NotRead::Unreadable),
        }
    }
    Ok(differs)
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
