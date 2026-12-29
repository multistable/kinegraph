// SPDX-License-Identifier: Apache-2.0
//! A deployment read back whole by its number: who made it, when, whether it pruned, its labels, its evidence and its changes, from six tables in one read.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use access::Space;
use graphs::{KindAndVersion, Name};
use kept_deployments::{NotRead, digest_of};
use postgres::{Pool, Row};
use releases::{Change, Deployment, Differs, Labels};
use serde_json::Map;

use crate::asked::{Asked, Value};
use crate::moves::Names;
use crate::reading::{in_places, read, workflow_of};
use crate::unserved::held;

/// Returns the deployment numbered `number` in `space`, or none where none of that number was kept with a record of who made it.
pub(crate) async fn deployment(
    pool: &Pool,
    names: &Names,
    space: &Space,
    number: NonZeroU32,
) -> Result<Option<Deployment>, NotRead> {
    let asked = texts(names).map(|text| Asked {
        text,
        values: vec![
            Value::text(space.as_str()),
            Value::Whole(i64::from(number.get())),
        ],
    });
    let [made, labels, evidence, changes, differs] = read(pool, asked).await?;
    let Some(made) = made.first() else {
        return Ok(None);
    };
    let made_at: &str = held(made.try_get(1))?;
    Ok(Some(Deployment {
        number,
        made_by: held(made.try_get(0))?,
        made_at: made_at.parse().map_err(|_| NotRead::Unreadable)?,
        prune: held(made.try_get(2))?,
        labels: labels_of(&labels)?,
        evidence: evidence_of(&evidence)?,
        changes: changes_of(&changes, differs_of(&differs)?)?,
    }))
}

/// Returns the five texts that read the deployment numbered `$2` in the space `$1`: who made it, when and whether it pruned; its labels; its evidence; its changes, each with the revision live after it, in the order of their workflows' names; and what differs in each, in the order of its places.
fn texts(names: &Names) -> [String; 5] {
    [
        format!(
            "SELECT made_by, made_at, prune FROM {made} WHERE space = $1 AND number = $2",
            made = names.made,
        ),
        format!(
            "SELECT name, text FROM {labels} WHERE space = $1 AND number = $2",
            labels = names.labels,
        ),
        format!(
            "SELECT evidence FROM {evidence} WHERE space = $1 AND number = $2",
            evidence = names.evidence,
        ),
        format!(
            "SELECT change.workflow, change.change, changed_to.digest \
             FROM {changes} AS change \
             LEFT JOIN {changed_to} AS changed_to USING (space, number, workflow) \
             WHERE change.space = $1 AND change.number = $2 ORDER BY change.workflow",
            changes = names.changes,
            changed_to = names.changed_to,
        ),
        format!(
            "SELECT workflow, list, place, name FROM {differs} \
             WHERE space = $1 AND number = $2 ORDER BY workflow, list, place",
            differs = names.differs,
        ),
    ]
}

/// Returns the labels that `rows` hold, each a name and its text.
fn labels_of(rows: &[Row]) -> Result<Labels, NotRead> {
    let labels = (rows.iter())
        .map(|row| {
            let name: &str = held(row.try_get(0))?;
            let name = name.parse().map_err(|_| NotRead::Unreadable)?;
            Ok((name, held(row.try_get(1))?))
        })
        .collect::<Result<BTreeMap<_, _>, NotRead>>()?;
    Labels::new(labels).ok_or(NotRead::Unreadable)
}

/// Returns the evidence that `rows` hold, one JSON object in one row at most, or none where there is no row.
fn evidence_of(rows: &[Row]) -> Result<Option<Map<String, serde_json::Value>>, NotRead> {
    (rows.first())
        .map(|row| {
            let text: &str = held(row.try_get(0))?;
            serde_json::from_str(text).map_err(|_| NotRead::Unreadable)
        })
        .transpose()
}

/// Returns the changes that `rows` hold, in their order, each with the revision live after it and, of `differs`, what differs, where it has them.
fn changes_of(
    rows: &[Row],
    mut differs: BTreeMap<String, Differs>,
) -> Result<Vec<Change>, NotRead> {
    (rows.iter())
        .map(|row| {
            let named: &str = held(row.try_get(0))?;
            let word: &str = held(row.try_get(1))?;
            let digest: Option<&str> = held(row.try_get(2))?;
            let workflow = workflow_of(named)?;
            let revision = digest.map(digest_of).transpose()?;
            match (word, revision, differs.remove(named)) {
                ("added", Some(revision), None) => Ok(Change::Added { workflow, revision }),
                ("retired", None, None) => Ok(Change::Retired { workflow }),
                ("changed", Some(revision), differs) => Ok(Change::Changed {
                    workflow,
                    revision,
                    differs: differs.unwrap_or_else(nothing),
                }),
                _ => Err(NotRead::Unreadable),
            }
        })
        .collect()
}

/// Returns what differs in each change that `rows` hold a name of, by the change's workflow, each list in the order of its places, which run from 0 with no gap.
fn differs_of(rows: &[Row]) -> Result<BTreeMap<String, Differs>, NotRead> {
    let mut lists: BTreeMap<(&str, &str), Vec<(i64, String)>> = BTreeMap::new();
    for row in rows {
        lists
            .entry((held(row.try_get(0))?, held(row.try_get(1))?))
            .or_default()
            .push((held(row.try_get(2))?, held(row.try_get(3))?));
    }
    let mut differs: BTreeMap<String, Differs> = BTreeMap::new();
    for ((workflow, list), placed) in lists {
        let written = in_places(placed)?;
        let of = differs.entry(workflow.to_owned()).or_insert_with(nothing);
        match list {
            "nodes" => {
                of.nodes = (written.iter())
                    .map(|name| Name::written(name).ok_or(NotRead::Unreadable))
                    .collect::<Result<_, _>>()?;
            }
            "fields" => of.fields = written,
            "kinds" => {
                of.kinds = (written.iter())
                    .map(|kind| KindAndVersion::written(kind).ok_or(NotRead::Unreadable))
                    .collect::<Result<_, _>>()?;
            }
            _ => return Err(NotRead::Unreadable),
        }
    }
    Ok(differs)
}

/// Returns what differs in a change of which no name is kept: three empty lists.
const fn nothing() -> Differs {
    Differs {
        nodes: Vec::new(),
        fields: Vec::new(),
        kinds: Vec::new(),
    }
}
