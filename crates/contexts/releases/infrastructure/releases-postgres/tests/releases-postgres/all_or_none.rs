// SPDX-License-Identifier: Apache-2.0
//! A deployment is kept all of it or none of it (deployments §5, law D1): where the database refuses one text of it, where the database refuses a row of any of its tables, and where the connection is lost at its commit, when the adapter is not told which.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;
use std::sync::Arc;

use kept_deployments::{Deployment, KeptDeployments, LiveKept, NotKept};
use kinegraph_releases_postgres::Tables;
use postgres::Pool;
use releases::{Change, Differs, Labels};
use serde_json::Map;

use crate::kept::{over, revision};
use crate::losing::{Lost, losing};
use crate::place::{database, run, said_to};
use crate::store::{NOTHING, shop, store};

/// Returns labels of `texts`, each a name and its text.
fn labels(texts: &[(&str, &str)]) -> Labels {
    let labels: BTreeMap<_, _> = (texts.iter())
        .map(|(name, text)| (name.parse().unwrap(), (*text).to_owned()))
        .collect();
    Labels::new(labels).unwrap()
}

/// Returns a deployment over none that writes a row in each of releases' ten tables: with a label and evidence, a revision of `orders` with a manifest added, and one of `refunds` changed, with two nodes, a field and a kind that differ.
fn whole() -> Deployment {
    let (orders, refunds) = (
        revision("orders", 1, "{}", &["{}"]),
        revision("refunds", 2, "{}", &[]),
    );
    let named = |name| graphs::Name::written(name).unwrap();
    Deployment {
        labels: labels(&[("commit", "4fc4313")]),
        evidence: Some(Map::new()),
        changes: vec![
            Change::Added {
                workflow: orders.workflow.clone(),
                revision: orders.digest.clone(),
            },
            Change::Changed {
                workflow: refunds.workflow.clone(),
                revision: refunds.digest.clone(),
                differs: Differs {
                    nodes: vec![named("pay"), named("make")],
                    fields: vec!["edges".to_owned()],
                    kinds: vec![graphs::KindAndVersion::written("shop.pay@1").unwrap()],
                },
            },
        ],
        ..over(0, &[&orders, &refunds])
    }
}

/// Returns `deployment` as it is read back under the number 1.
fn as_the_first(deployment: Deployment) -> releases::Deployment {
    releases::Deployment {
        number: NonZeroU32::MIN,
        made_by: deployment.made_by,
        made_at: deployment.made_at,
        prune: deployment.prune,
        labels: deployment.labels,
        evidence: deployment.evidence,
        changes: deployment.changes,
    }
}

/// A deployment one text of which the database refuses leaves the space as it was.
///
/// Scenario: a deployment is kept with its labels and its revisions; a second, over it, of three revisions, one of a workflow that the first keeps too, whose change names a node that differs by a name made with U+0000 in it, which `written` takes in no name and the database refuses, is given to the adapter; then what is live is asked, each deployment by its number, and the second's revisions.
///
/// Expected behavior:
/// - the second is unavailable;
/// - what is live is the first deployment's, its number the last and its revisions with their texts;
/// - the first is read back as it was kept, its labels among it, and there is no second;
/// - none of the second's revisions is kept.
#[test]
fn a_deployment_with_a_text_that_the_database_refuses_leaves_the_space_as_it_was() {
    let Some(place) = database("refused_text") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let space = shop();
        let first = whole();
        tables.keep(&space, &first).await.unwrap();
        let made = [
            revision("audit", 3, "{}", &["{}"]),
            revision("orders", 4, "{}", &["{}"]),
            revision("returns", 5, "{}", &[]),
        ];
        let second = Deployment {
            labels: labels(&[("commit", "a1b2c3d"), ("team", "shop")]),
            changes: vec![Change::Changed {
                workflow: made[1].workflow.clone(),
                revision: made[1].digest.clone(),
                differs: Differs {
                    nodes: vec![graphs::Name("a\0b".to_owned())],
                    fields: Vec::new(),
                    kinds: Vec::new(),
                },
            }],
            ..over(1, &made.each_ref())
        };
        let asked: BTreeSet<_> = (made.iter())
            .map(|kept| (kept.workflow.clone(), kept.digest.clone()))
            .collect();

        let kept = tables.keep(&space, &second).await;

        assert_eq!(kept, Err(NotKept::Unavailable));
        assert_eq!(
            tables.live(&space).await,
            Ok(LiveKept {
                last: Some(NonZeroU32::MIN),
                revisions: first.live.clone(),
            })
        );
        assert_eq!(
            (
                tables.deployment(&space, NonZeroU32::MIN).await,
                tables.deployment(&space, NonZeroU32::new(2).unwrap()).await,
                tables.revisions(&space, &asked).await,
            ),
            (Ok(Some(as_the_first(first))), Ok(None), Ok(Vec::new()))
        );
    });
}

/// A keep whose connection is lost at its commit is kept whole or not at all, and the next keep over the same number says which.
///
/// Scenario: in a schema for each, an adapter reaches the database through a listener that passes the bytes of its connection on, and that loses the connection before the commit is passed on, or once the database has answered it and before the answer is passed on; the adapter is asked to keep a deployment that writes a row in each table; then another adapter, which reaches the database itself, is asked what is live and for the deployment numbered 1, and to keep a deployment over the same number.
///
/// Expected behavior:
/// - each time the first keep answers that it is unavailable;
/// - lost before the commit, nothing is live and there is no deployment, and the next keep over the same number is kept as the first;
/// - lost after it, the deployment is live and is read back whole, and the next keep over the same number has moved.
#[test]
fn a_keep_whose_commit_is_not_answered_is_kept_whole_or_not_at_all() {
    for lost in [Lost::BeforeTheCommit, Lost::AfterTheCommit] {
        let Some(place) = database("lost") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let through = losing(&place, lost, 1).await;
            let losing = Tables::new(Arc::new(Pool::new(&through).unwrap()));
            let (space, deployment) = (shop(), whole());

            let kept = losing.keep(&space, &deployment).await;
            let live = tables.live(&space).await;
            let read = tables.deployment(&space, NonZeroU32::MIN).await;
            let next = tables.keep(&space, &over(0, &[])).await;

            let expected = match lost {
                Lost::BeforeTheCommit => (Ok(NOTHING), Ok(None), Ok(NonZeroU32::MIN)),
                Lost::AfterTheCommit => (
                    Ok(LiveKept {
                        last: Some(NonZeroU32::MIN),
                        revisions: deployment.live.clone(),
                    }),
                    Ok(Some(as_the_first(deployment))),
                    Err(NotKept::Moved),
                ),
            };
            assert_eq!(kept, Err(NotKept::Unavailable), "{lost:?}");
            assert_eq!((live, read, next), expected, "{lost:?}");
        });
    }
}

/// A keep that the database refuses at any of its tables keeps nothing of it, and takes no number (deployments §5, law D1; §7).
///
/// Scenario: a deployment that writes a row in each of the ten tables is given to the adapter in a schema whose tables are each given in turn a trigger that refuses every row written; after each refusal it is asked what is live and for the deployment numbered 1, and the trigger is dropped. Then the deployment is kept, and read back.
///
/// Expected behavior:
/// - each time the keep is unavailable, nothing is live, no deployment is the space's last, and deployment 1 is none;
/// - with no trigger, it is kept as the space's first, with its labels, its evidence and its changes.
#[test]
fn a_keep_that_the_database_refuses_at_any_table_keeps_nothing() {
    let Some(place) = database("refused") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let refusing = place.schema.table("refusing");
        said_to(
            &pool,
            &[&format!(
                "CREATE FUNCTION {refusing}() RETURNS trigger LANGUAGE plpgsql \
                 AS $$ BEGIN RAISE EXCEPTION 'refused'; END $$"
            )],
        )
        .await;
        let space = shop();
        let deployment = whole();
        for table in [
            "releases_deployments",
            "releases_revisions",
            "releases_manifests",
            "releases_live",
            "releases_made",
            "releases_labels",
            "releases_evidence",
            "releases_changes",
            "releases_changed_to",
            "releases_differs",
        ] {
            let on = place.schema.table(table);
            let trigger = format!(
                "CREATE TRIGGER refused BEFORE INSERT ON {on} \
                 FOR EACH ROW EXECUTE FUNCTION {refusing}()"
            );
            said_to(&pool, &[&trigger]).await;
            let kept = tables.keep(&space, &deployment).await;
            let read = tables.deployment(&space, NonZeroU32::MIN).await;
            let live = tables.live(&space).await;
            said_to(&pool, &[&format!("DROP TRIGGER refused ON {on}")]).await;

            assert_eq!(
                (kept, read, live),
                (Err(NotKept::Unavailable), Ok(None), Ok(NOTHING)),
                "{table}"
            );
        }

        assert_eq!(tables.keep(&space, &deployment).await, Ok(NonZeroU32::MIN));
        assert_eq!(
            tables.deployment(&space, NonZeroU32::MIN).await,
            Ok(Some(as_the_first(deployment)))
        );
    });
}
