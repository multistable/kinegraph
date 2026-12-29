// SPDX-License-Identifier: Apache-2.0
//! What the adapter writes: a deployment, whole, in one transaction over the number that it was judged against. Its first call reads the space's last number and takes the next by the key of the space and the number, on which any other keep over the same number waits; its second writes the rest and commits.

use std::num::NonZeroU32;

use access::Space;
use deployments::Kept;
use kept_deployments::{Deployment, NotKept, NotRead};
use postgres::{Fault, Pool, Transaction};
use releases::{Change, Differs};

use crate::asked::{Asked, Value, parameters, statements};
use crate::moves::Names;
use crate::reading::{greatest, last};
use crate::unserved::{not_kept, unserved};

/// Keeps `deployment` in `space`, all of it or none of it, and returns its number.
///
/// Where its number is not taken, or the evidence cannot be written as text, the transaction is rolled back, and what the rollback meets changes nothing of the answer: a transaction that is not committed keeps nothing.
pub(crate) async fn keep(
    pool: &Pool,
    names: &Names,
    space: &Space,
    deployment: &Deployment,
) -> Result<NonZeroU32, NotKept> {
    let failed = |fault: Fault| not_kept(unserved(&fault));
    let writing = pool.take().await.map_err(failed)?.write();
    let (writing, taken) = (take(writing, names, space, deployment.after).await).map_err(failed)?;
    let written = taken.and_then(|number| {
        let asked = rest(names, space, number, deployment).map_err(not_kept)?;
        Ok((number, asked))
    });
    match written {
        Ok((number, asked)) => {
            let parameters = parameters(&asked);
            (writing.commit(&statements(&asked, &parameters)).await).map_err(failed)?;
            Ok(number)
        }
        Err(refused) => {
            drop(writing.rollback().await);
            Err(refused)
        }
    }
}

/// Reads the last number of `space` in `writing` and takes the number after `after` for a deployment, in one call, and returns the transaction with that number, or with why the deployment is not kept: nothing that the transaction wrote is then to stay.
///
/// The number's row is written only where the table's key holds none of it: where another transaction has written it and not ended, the statement waits for that one's end, and writes the row where that one was rolled back, and none where it was committed. So of keeps over one number, one alone is given the next. The number taken is the one after the last, or it is not kept, so none is passed over.
async fn take(
    writing: Transaction,
    names: &Names,
    space: &Space,
    after: Option<NonZeroU32>,
) -> Result<(Transaction, Result<NonZeroU32, NotKept>), Fault> {
    let next = after.map_or(Some(NonZeroU32::MIN), |after| after.checked_add(1));
    let taking = next.map(|next| Asked {
        text: format!(
            "INSERT INTO {deployments} (space, number) VALUES ($1, $2) \
             ON CONFLICT (space, number) DO NOTHING RETURNING number",
            deployments = names.deployments,
        ),
        values: vec![
            Value::text(space.as_str()),
            Value::Whole(i64::from(next.get())),
        ],
    });
    let asked: Vec<Asked<'_>> = [greatest(names, space)].into_iter().chain(taking).collect();
    let parameters = parameters(&asked);
    let (writing, answers) = writing.send(&statements(&asked, &parameters)).await?;
    let mut answers = answers.into_iter();
    let stands = last(&answers.next().unwrap_or_default());
    let written = answers.next().unwrap_or_default();
    let taken = match (stands, next) {
        (Err(not_read), _) => Err(not_kept(not_read)),
        (Ok(last), _) if last != after => Err(NotKept::Moved),
        (Ok(_), None) => Err(NotKept::Unavailable),
        (Ok(_), Some(_)) if written.is_empty() => Err(NotKept::Moved),
        (Ok(_), Some(next)) => Ok(next),
    };
    Ok((writing, taken))
}

/// Returns what writes the rest of `deployment`, kept in `space` under `number`, once its number is taken: nine statements at most, however much it holds, since a table of several rows is given the lists of its columns; or [`NotRead::Unavailable`] where the evidence cannot be written as text.
fn rest<'d>(
    names: &Names,
    space: &'d Space,
    number: NonZeroU32,
    deployment: &'d Deployment,
) -> Result<Vec<Asked<'d>>, NotRead> {
    let key = Key {
        space: space.as_str(),
        number: i64::from(number.get()),
    };
    let evidence = (deployment.evidence.as_ref())
        .map(serde_json::to_string)
        .transpose()
        .map_err(|_| NotRead::Unavailable)?;
    Ok(made(names, key, deployment)
        .into_iter()
        .chain(evidence.map(|text| given(names, key, text)))
        .chain(made_live(names, key, &deployment.live))
        .chain(changed(names, key, &deployment.changes))
        .collect())
}

/// The key of a deployment, which most of its rows open with.
#[derive(Clone, Copy, Debug)]
struct Key<'d> {
    /// The space.
    space: &'d str,
    /// The number.
    number: i64,
}

impl<'d> Key<'d> {
    /// Returns `text` as a statement whose values are the space, the number and then `columns`.
    fn asked(self, text: String, columns: impl IntoIterator<Item = Value<'d>>) -> Asked<'d> {
        Asked {
            text,
            values: [Value::text(self.space), Value::Whole(self.number)]
                .into_iter()
                .chain(columns)
                .collect(),
        }
    }
}

/// Returns what keeps who made the deployment of `key`, when, whether it pruned, and its labels.
fn made<'d>(names: &Names, key: Key<'d>, deployment: &'d Deployment) -> [Asked<'d>; 2] {
    let (labels, texts) = (deployment.labels.as_map().iter())
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .unzip();
    [
        key.asked(
            format!(
                "INSERT INTO {made} (space, number, made_by, made_at, prune) \
                 VALUES ($1, $2, $3, $4, $5)",
                made = names.made,
            ),
            [
                Value::text(&deployment.made_by),
                Value::text(deployment.made_at.to_string()),
                Value::Truth(deployment.prune),
            ],
        ),
        key.asked(
            format!(
                "INSERT INTO {labels} (space, number, name, text) \
                 SELECT $1, $2, label.* FROM unnest($3, $4) AS label",
                labels = names.labels,
            ),
            [Value::Texts(labels), Value::Texts(texts)],
        ),
    ]
}

/// Returns what keeps `text`, the evidence of the deployment of `key`.
fn given<'d>(names: &Names, key: Key<'d>, text: String) -> Asked<'d> {
    key.asked(
        format!(
            "INSERT INTO {evidence} (space, number, evidence) VALUES ($1, $2, $3)",
            evidence = names.evidence,
        ),
        [Value::text(text)],
    )
}

/// Returns what keeps each revision of `live` in the space of `key` where it is not kept already, with its manifests in their places, and makes it its workflow's live revision.
///
/// A revision kept already is left as it is, and so are its manifests: `added` holds the rows written here alone, and a manifest is written only of one of them.
fn made_live<'d>(names: &Names, key: Key<'d>, live: &'d [Kept]) -> [Asked<'d>; 2] {
    let workflows: Vec<_> = live.iter().map(|kept| kept.workflow.as_str()).collect();
    let digests: Vec<_> = live.iter().map(|kept| kept.digest.as_str()).collect();
    let documents = live.iter().map(|kept| kept.document.as_str()).collect();
    let (mut of_workflow, mut of_digest) = (Vec::new(), Vec::new());
    let (mut places, mut manifests) = (Vec::new(), Vec::new());
    for kept in live {
        for (place, manifest) in (0..).zip(&kept.manifests) {
            of_workflow.push(kept.workflow.as_str());
            of_digest.push(kept.digest.as_str());
            places.push(place);
            manifests.push(manifest.as_str());
        }
    }
    [
        Asked {
            text: format!(
                "WITH added AS ( \
                     INSERT INTO {revisions} (space, workflow, digest, document) \
                     SELECT $1, made.* FROM unnest($2, $3, $4) AS made \
                     ON CONFLICT (space, workflow, digest) DO NOTHING \
                     RETURNING workflow, digest \
                 ) \
                 INSERT INTO {manifests} (space, workflow, digest, place, manifest) \
                 SELECT $1, workflow, digest, placed.place, placed.manifest \
                 FROM unnest($5, $6, $7, $8) AS placed (workflow, digest, place, manifest) \
                 JOIN added USING (workflow, digest)",
                revisions = names.revisions,
                manifests = names.manifests,
            ),
            values: vec![
                Value::text(key.space),
                Value::Texts(workflows.clone()),
                Value::Texts(digests.clone()),
                Value::Texts(documents),
                Value::Texts(of_workflow),
                Value::Texts(of_digest),
                Value::Wholes(places),
                Value::Texts(manifests),
            ],
        },
        Asked {
            text: format!(
                "INSERT INTO {live} (space, workflow, digest) \
                 SELECT $1, made.* FROM unnest($2, $3) AS made \
                 ON CONFLICT (space, workflow) DO UPDATE SET digest = excluded.digest",
                live = names.live,
            ),
            values: vec![
                Value::text(key.space),
                Value::Texts(workflows),
                Value::Texts(digests),
            ],
        },
    ]
}

/// Returns what keeps `changes`, the changes of the deployment of `key`, each with its word, the revision live after it and what differs, where it has them; and what takes away the live revision of each workflow that they retire, whose revisions stay kept.
fn changed<'d>(names: &Names, key: Key<'d>, changes: &'d [Change]) -> [Asked<'d>; 4] {
    let (mut workflows, mut words) = (Vec::new(), Vec::new());
    let (mut to, mut digests, mut retired) = (Vec::new(), Vec::new(), Vec::new());
    let (mut of, mut lists) = (Vec::new(), Vec::new());
    let (mut places, mut differing) = (Vec::new(), Vec::new());
    for change in changes {
        let (word, workflow, revision, differs) = match change {
            Change::Added { workflow, revision } => ("added", workflow, Some(revision), None),
            Change::Retired { workflow } => ("retired", workflow, None, None),
            Change::Changed {
                workflow,
                revision,
                differs,
            } => ("changed", workflow, Some(revision), Some(differs)),
        };
        let workflow = workflow.as_str();
        workflows.push(workflow);
        words.push(word);
        if let Some(revision) = revision {
            to.push(workflow);
            digests.push(revision.as_str());
        } else {
            retired.push(workflow);
        }
        for (list, names) in differs.map(listed).into_iter().flatten() {
            for (place, name) in (0..).zip(names) {
                of.push(workflow);
                lists.push(list);
                places.push(place);
                differing.push(name);
            }
        }
    }
    [
        key.asked(
            format!(
                "INSERT INTO {changes} (space, number, workflow, change) \
                 SELECT $1, $2, change.* FROM unnest($3, $4) AS change",
                changes = names.changes,
            ),
            [Value::Texts(workflows), Value::Texts(words)],
        ),
        key.asked(
            format!(
                "INSERT INTO {changed_to} (space, number, workflow, digest) \
                 SELECT $1, $2, live.* FROM unnest($3, $4) AS live",
                changed_to = names.changed_to,
            ),
            [Value::Texts(to), Value::Texts(digests)],
        ),
        key.asked(
            format!(
                "INSERT INTO {differs} (space, number, workflow, list, place, name) \
                 SELECT $1, $2, name.* FROM unnest($3, $4, $5, $6) AS name",
                differs = names.differs,
            ),
            [
                Value::Texts(of),
                Value::Texts(lists),
                Value::Wholes(places),
                Value::Texts(differing),
            ],
        ),
        Asked {
            text: format!(
                "DELETE FROM {live} WHERE space = $1 AND workflow = ANY ($2)",
                live = names.live,
            ),
            values: vec![Value::text(key.space), Value::Texts(retired)],
        },
    ]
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
