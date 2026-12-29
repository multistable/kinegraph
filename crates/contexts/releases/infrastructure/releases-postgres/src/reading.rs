// SPDX-License-Identifier: Apache-2.0
//! What the adapter reads: what is live in a space, its revisions asked for, its workflows, the live revision of one workflow, a deployment by its number, and the spaces in which something was deployed. Each is one read of the wrapper, whose statements go together, in one round trip, and which is ended before a row of it is judged; each row is read as the port's type, or answered as [`NotRead::Unreadable`] where it does not hold what was kept.

use std::collections::{BTreeMap, BTreeSet};
use std::num::{NonZeroU8, NonZeroU32};

use access::Space;
use deployments::Kept;
use graphs::{Digest, WorkflowName};
use kept_deployments::{LiveKept, NotRead};
use postgres::{Pool, Row};
use releases::Workflow;

use crate::asked::{Asked, Value, parameters, statements};
use crate::moves::Names;
use crate::unserved::{held, unserved};

/// Opens one read on a connection of `pool`, sends `asked` in it with its end, and returns the rows that each answers, in their order: one state of the rows throughout, as `Connection::read` holds it, in one round trip.
pub(crate) async fn read<const COUNT: usize>(
    pool: &Pool,
    asked: [Asked<'_>; COUNT],
) -> Result<[Vec<Row>; COUNT], NotRead> {
    let parameters = parameters(&asked);
    let statements = statements(&asked, &parameters);
    let connection = (pool.take().await).map_err(|fault| unserved(&fault))?;
    let (_, answers) =
        (connection.read().commit(&statements).await).map_err(|fault| unserved(&fault))?;
    answers.try_into().map_err(|_| NotRead::Unavailable)
}

/// Returns what is live in `space`.
pub(crate) async fn live(pool: &Pool, names: &Names, space: &Space) -> Result<LiveKept, NotRead> {
    let revisions = format!(
        "SELECT live.workflow, live.digest, kept.document \
         FROM {live} AS live LEFT JOIN {revisions} AS kept USING (space, workflow, digest) \
         WHERE live.space = $1 ORDER BY live.workflow",
        live = names.live,
        revisions = names.revisions,
    );
    let manifests = format!(
        "SELECT placed.workflow, placed.digest, placed.place, placed.manifest \
         FROM {live} AS live JOIN {manifests} AS placed USING (space, workflow, digest) \
         WHERE live.space = $1 ORDER BY placed.place",
        live = names.live,
        manifests = names.manifests,
    );
    let of_space = |text| Asked {
        text,
        values: vec![Value::text(space.as_str())],
    };
    let asked = [
        greatest(names, space),
        of_space(revisions),
        of_space(manifests),
    ];
    let [greatest, revisions, manifests] = read(pool, asked).await?;
    Ok(LiveKept {
        last: last(&greatest)?,
        revisions: kept(&revisions, &manifests)?,
    })
}

/// Returns the revision kept in `space` of each workflow of `asked` under the digest beside it, leaving out each that is not kept.
pub(crate) async fn revisions(
    pool: &Pool,
    names: &Names,
    space: &Space,
    asked: &BTreeSet<(WorkflowName, Digest)>,
) -> Result<Vec<Kept>, NotRead> {
    let revisions = format!(
        "SELECT kept.workflow, kept.digest, kept.document \
         FROM unnest($2, $3) AS asked (workflow, digest) \
         JOIN {revisions} AS kept USING (workflow, digest) WHERE kept.space = $1",
        revisions = names.revisions,
    );
    let manifests = format!(
        "SELECT placed.workflow, placed.digest, placed.place, placed.manifest \
         FROM unnest($2, $3) AS asked (workflow, digest) \
         JOIN {manifests} AS placed USING (workflow, digest) \
         WHERE placed.space = $1 ORDER BY placed.place",
        manifests = names.manifests,
    );
    let (workflows, digests): (Vec<_>, Vec<_>) = (asked.iter())
        .map(|(workflow, digest)| (workflow.as_str(), digest.as_str()))
        .unzip();
    let asked = [revisions, manifests].map(|text| Asked {
        text,
        values: vec![
            Value::text(space.as_str()),
            Value::Texts(workflows.clone()),
            Value::Texts(digests.clone()),
        ],
    });
    let [revisions, manifests] = read(pool, asked).await?;
    kept(&revisions, &manifests)
}

/// Returns the workflows of `space` past `after`, each that has a revision kept or a live one, with the digest of its live revision or none, in the order of their names, at most `limit` of them. Where no `after` is given they are asked from the empty text on, so that every row is met, one named by the empty text among them, which no workflow is.
pub(crate) async fn workflows(
    pool: &Pool,
    names: &Names,
    space: &Space,
    after: Option<&WorkflowName>,
    limit: NonZeroU8,
) -> Result<Vec<Workflow>, NotRead> {
    let past = if after.is_some() { ">" } else { ">=" };
    let text = format!(
        "SELECT named.workflow, live.digest FROM ( \
             SELECT workflow FROM {revisions} WHERE space = $1 AND workflow {past} $2 \
             UNION SELECT workflow FROM {live} WHERE space = $1 AND workflow {past} $2 \
         ) AS named \
         LEFT JOIN {live} AS live ON live.space = $1 AND live.workflow = named.workflow \
         ORDER BY named.workflow LIMIT $3",
        revisions = names.revisions,
        live = names.live,
    );
    let values = vec![
        Value::text(space.as_str()),
        Value::text(after.map_or("", WorkflowName::as_str)),
        Value::Whole(i64::from(limit.get())),
    ];
    let [rows] = read(pool, [Asked { text, values }]).await?;
    (rows.iter())
        .map(|row| {
            let revision: Option<&str> = held(row.try_get(1))?;
            Ok(Workflow {
                name: workflow_of(held(row.try_get(0))?)?,
                revision: revision.map(digest_of).transpose()?,
            })
        })
        .collect()
}

/// Returns the digest of the live revision of `workflow` in `space`, or none where it has none, by the key of the table of live revisions.
pub(crate) async fn live_of(
    pool: &Pool,
    names: &Names,
    space: &Space,
    workflow: &WorkflowName,
) -> Result<Option<Digest>, NotRead> {
    let text = format!(
        "SELECT digest FROM {live} WHERE space = $1 AND workflow = $2",
        live = names.live,
    );
    let values = vec![Value::text(space.as_str()), Value::text(workflow.as_str())];
    let [rows] = read(pool, [Asked { text, values }]).await?;
    (rows.first())
        .map(|row| digest_of(held(row.try_get(0))?))
        .transpose()
}

/// Returns each space in which a deployment was kept.
pub(crate) async fn spaces(pool: &Pool, names: &Names) -> Result<BTreeSet<Space>, NotRead> {
    let text = format!(
        "SELECT DISTINCT space FROM {deployments}",
        deployments = names.deployments,
    );
    let values = Vec::new();
    let [rows] = read(pool, [Asked { text, values }]).await?;
    (rows.iter())
        .map(|row| {
            let space: &str = held(row.try_get(0))?;
            space.parse().map_err(|_| NotRead::Unreadable)
        })
        .collect()
}

/// Returns what asks for the greatest number of a deployment kept in `space`, whose answer [`last`] reads.
pub(crate) fn greatest<'v>(names: &Names, space: &'v Space) -> Asked<'v> {
    Asked {
        text: format!(
            "SELECT max(number) FROM {deployments} WHERE space = $1",
            deployments = names.deployments,
        ),
        values: vec![Value::text(space.as_str())],
    }
}

/// Returns the number of a space's last deployment, or none where it has none, from the answer of [`greatest`]: held to its range here, whatever the table's own check admits.
pub(crate) fn last(rows: &[Row]) -> Result<Option<NonZeroU32>, NotRead> {
    let greatest: Option<i64> = match rows.first() {
        Some(row) => held(row.try_get(0))?,
        None => None,
    };
    greatest
        .map(|number| {
            (u32::try_from(number).ok())
                .and_then(NonZeroU32::new)
                .ok_or(NotRead::Unreadable)
        })
        .transpose()
}

/// Returns the revisions whose workflows, digests and documents' texts are `revisions`, in their order, each with its manifests of `manifests`, whose rows are in the order of their places.
///
/// A digest that is live with no revision kept has no document, and is [`NotRead::Unreadable`]; and so is a revision whose manifests' places do not run from 0 with no gap, as the adapter writes them: a manifest there that the revision was not kept with, or one gone, would change the texts that it reads back.
fn kept(revisions: &[Row], manifests: &[Row]) -> Result<Vec<Kept>, NotRead> {
    let mut of: BTreeMap<(&str, &str), Vec<(i64, String)>> = BTreeMap::new();
    for row in manifests {
        of.entry((held(row.try_get(0))?, held(row.try_get(1))?))
            .or_default()
            .push((held(row.try_get(2))?, held(row.try_get(3))?));
    }
    (revisions.iter())
        .map(|row| {
            let (workflow, digest) = (held(row.try_get(0))?, held(row.try_get(1))?);
            Ok(Kept {
                workflow: workflow_of(workflow)?,
                digest: digest_of(digest)?,
                document: held(row.try_get(2))?,
                manifests: in_places(of.remove(&(workflow, digest)).unwrap_or_default())?,
            })
        })
        .collect()
}

/// Returns the texts of `placed`, given in the order of their places, or [`NotRead::Unreadable`] where the places do not run from 0 with no gap.
pub(crate) fn in_places(placed: Vec<(i64, String)>) -> Result<Vec<String>, NotRead> {
    (placed.into_iter().zip(0..))
        .map(|((place, text), expected)| {
            (place == expected)
                .then_some(text)
                .ok_or(NotRead::Unreadable)
        })
        .collect()
}

/// Returns the workflow's name that `text` writes, or [`NotRead::Unreadable`] where it is not written as one is.
pub(crate) fn workflow_of(text: &str) -> Result<WorkflowName, NotRead> {
    WorkflowName::written(text).ok_or(NotRead::Unreadable)
}

/// Returns the digest that `text` writes, or [`NotRead::Unreadable`] where it is not written as deployments §1 writes one.
pub(crate) fn digest_of(text: &str) -> Result<Digest, NotRead> {
    text.parse().map_err(|_| NotRead::Unreadable)
}
