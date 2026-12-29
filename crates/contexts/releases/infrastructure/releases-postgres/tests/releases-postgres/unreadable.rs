// SPDX-License-Identifier: Apache-2.0
//! What the tables hold and the adapter cannot read back as it was kept is answered as unreadable, and never panics the adapter: a row that this adapter could not have written, as another tool may write one, and a table, a column or a type that is not as releases' moves made it.

use std::num::NonZeroU8;

use graphs::{Digest, WorkflowName};
use kept_deployments::KeptDeployments;
use releases::Workflow;

use crate::answer::Answer;
use crate::answer::Answer::{Answered as Read, Unreadable as Not};
use crate::answers::answers;
use crate::kept::{over, revision};
use crate::place::{Place, database, run, said_to};
use crate::store::{shop, store};

/// What another tool writes, each one statement in which `@` stands for the schema and a dot and `#` for the schema alone, and what each call of [`answers`] then answers.
type Case = (&'static [&'static str], [Answer; 7]);

/// Writes `texts` in the schema of `place`, one transaction for them all.
async fn planted(place: &Place, pool: &postgres::Pool, texts: &[&str]) {
    let schema = format!("{}.", place.schema.quoted());
    let texts: Vec<String> = (texts.iter())
        .map(|text| {
            text.replace('@', &schema)
                .replace('#', place.schema.quoted())
        })
        .collect();
    said_to(pool, &texts.iter().map(String::as_str).collect::<Vec<_>>()).await;
}

/// Asserts that, for each of `cases`, in a schema of its own in which one deployment of `orders` was kept in `shop`, each call answers as the case says once its rows are written.
fn hold(cases: &[Case]) {
    for (texts, expected) in cases {
        let Some(place) = database("unreadable") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            let made = revision("orders", 1, "{}", &["{}"]);
            tables.keep(&shop(), &over(0, &[&made])).await.unwrap();
            planted(&place, &pool, texts).await;

            assert_eq!(answers(&tables).await, *expected, "{texts:?}");
        });
    }
}

/// A row of what is live, of a revision or of a space that no deployment writes is answered as unreadable by each call that reads it, access's port among them, and by no other call.
///
/// Scenario: in a schema for each, which kept one deployment, another tool writes, with a table's check or key dropped where it must: a digest of a live revision not written as deployments §1 writes one; a live revision of no revision kept; a space's name that principals §1 does not admit; a deployment's number of 2³² + 1, which 32 bits would hold as the 1 that is kept, and one of 0 with no other; a live revision of a workflow whose name is not of its form, one of a workflow named by the empty text, and one of a workflow named by 64 letters; a manifest of the kept revision at a place past the one after its last, and one at its second place with the first gone. Then the adapter is asked what is live, the revision kept, the workflows, the live revision of `orders`, the spaces, to keep a deployment over the one kept, and the deployment kept.
///
/// Expected behavior:
/// - the digest: what is live, the workflows and the live revision of `orders` are unreadable;
/// - the live revision of no revision kept: what is live is unreadable, since it cannot give it;
/// - the space's name: the spaces are unreadable;
/// - each number: what is live and the keep are unreadable;
/// - each workflow's name: what is live and the workflows are unreadable;
/// - each of the manifests' places: what is live and the revision are unreadable;
/// - every other call answers.
#[test]
fn a_row_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    hold(&[
        (
            &[
                "ALTER TABLE @releases_live DROP CONSTRAINT releases_live_space_workflow_digest_fkey",
                "UPDATE @releases_live SET digest = 'sha256:none'",
            ],
            [Not, Read, Not, Not, Read, Read, Read],
        ),
        (LIVE_OF_NONE, [Not, Read, Read, Read, Read, Read, Read]),
        (
            &["INSERT INTO @releases_deployments VALUES ('Not A Space', 1)"],
            [Read, Read, Read, Read, Not, Read, Read],
        ),
        (
            &[
                "ALTER TABLE @releases_deployments DROP CONSTRAINT releases_deployments_number_check",
                "INSERT INTO @releases_deployments VALUES ('shop', 4294967297)",
            ],
            [Not, Read, Read, Read, Read, Not, Read],
        ),
        (
            &[
                "ALTER TABLE @releases_deployments DROP CONSTRAINT releases_deployments_number_check",
                "TRUNCATE @releases_deployments CASCADE",
                "INSERT INTO @releases_deployments VALUES ('shop', 0)",
            ],
            [Not, Read, Read, Read, Read, Not, Read],
        ),
        (
            &[
                "INSERT INTO @releases_revisions SELECT space, 'Orders Two!', digest, '{}' FROM @releases_live",
                "INSERT INTO @releases_live SELECT space, 'Orders Two!', digest FROM @releases_live",
            ],
            [Not, Read, Not, Read, Read, Read, Read],
        ),
        (
            &[
                "INSERT INTO @releases_revisions SELECT space, '', digest, '{}' FROM @releases_live",
                "INSERT INTO @releases_live SELECT space, '', digest FROM @releases_live",
            ],
            [Not, Read, Not, Read, Read, Read, Read],
        ),
        (
            &[
                "INSERT INTO @releases_revisions SELECT space, repeat('w', 64), digest, '{}' FROM @releases_live",
                "INSERT INTO @releases_live SELECT space, repeat('w', 64), digest FROM @releases_live",
            ],
            [Not, Read, Not, Read, Read, Read, Read],
        ),
        (
            &[
                "INSERT INTO @releases_manifests SELECT space, workflow, digest, 5, '{}' FROM @releases_live",
            ],
            [Not, Not, Read, Read, Read, Read, Read],
        ),
        (
            &["UPDATE @releases_manifests SET place = 1"],
            [Not, Not, Read, Read, Read, Read, Read],
        ),
    ]);
}

/// What another tool writes so that the live revision of `orders` is one of no revision kept.
const LIVE_OF_NONE: &[&str] = &[
    "ALTER TABLE @releases_live DROP CONSTRAINT releases_live_space_workflow_digest_fkey",
    "UPDATE @releases_live SET digest = 'sha256:2222222222222222222222222222222222222222222222222222222222222222'",
];

/// A live revision of no revision kept is listed as it stands, by its workflow's name and its digest, which are all that the workflows and the live revision of one workflow read.
///
/// Scenario: in a schema that kept one deployment of `orders`, another tool writes the live revision of `orders` as one of no revision kept, its foreign key dropped; the workflows are asked, and the live revision of `orders`.
///
/// Expected behavior:
/// - the workflows are `orders` with that digest;
/// - the live revision of `orders` is that digest.
#[test]
fn a_live_revision_of_no_revision_kept_is_listed_as_it_stands() {
    let Some(place) = database("live_of_none") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let made = revision("orders", 1, "{}", &[]);
        tables.keep(&shop(), &over(0, &[&made])).await.unwrap();
        planted(&place, &pool, LIVE_OF_NONE).await;
        let (orders, digest) = (
            WorkflowName::written("orders").unwrap(),
            Digest::from_sha256([0x22; 32]),
        );

        assert_eq!(
            (
                tables.workflows(&shop(), None, NonZeroU8::MAX).await,
                tables.live_of(&shop(), &orders).await,
            ),
            (
                Ok(vec![Workflow {
                    name: orders,
                    revision: Some(digest.clone()),
                }]),
                Ok(Some(digest)),
            )
        );
    });
}

/// A row of a deployment kept whole that no deployment writes makes that deployment unreadable, and no other call.
///
/// Scenario: in a schema for each, which kept one deployment, whose one change adds `orders`, another tool writes, with a table's check dropped where it must: its instant as no instant is written; a label whose name principals §1 does not admit; evidence that is a list, and evidence that is no JSON; its change as a retirement, though it holds a revision, and as `removed`; its change with no revision; a change of a workflow whose name is not of its form; its change of `added` with a name of what differs; and, its change written as `changed`, a name at the second place of a list with none at the first, a name in the list `edges`, a node whose name document §2 does not admit, a node whose name is 64 letters, and a kind with no version. Then the adapter is asked what [`answers`] asks.
///
/// Expected behavior:
/// - each time, the deployment is unreadable, and every other call answers.
#[test]
fn a_deployment_that_the_adapter_cannot_read_is_answered_as_unreadable() {
    let cases: [&[&str]; 14] = [
        &["UPDATE @releases_made SET made_at = 'not an instant'"],
        &["INSERT INTO @releases_labels VALUES ('shop', 1, 'Not A Name', 'x')"],
        &["INSERT INTO @releases_evidence VALUES ('shop', 1, '[]')"],
        &["INSERT INTO @releases_evidence VALUES ('shop', 1, '{')"],
        &["UPDATE @releases_changes SET change = 'retired'"],
        &[
            "ALTER TABLE @releases_changes DROP CONSTRAINT releases_changes_change_check",
            "UPDATE @releases_changes SET change = 'removed'",
        ],
        &["DELETE FROM @releases_changed_to"],
        &["INSERT INTO @releases_changes VALUES ('shop', 1, 'Orders Two!', 'retired')"],
        &["INSERT INTO @releases_differs VALUES ('shop', 1, 'orders', 'nodes', 0, 'pay')"],
        &[
            "UPDATE @releases_changes SET change = 'changed'",
            "INSERT INTO @releases_differs VALUES ('shop', 1, 'orders', 'nodes', 1, 'pay')",
        ],
        &[
            "UPDATE @releases_changes SET change = 'changed'",
            "ALTER TABLE @releases_differs DROP CONSTRAINT releases_differs_list_check",
            "INSERT INTO @releases_differs VALUES ('shop', 1, 'orders', 'edges', 0, 'pay')",
        ],
        &[
            "UPDATE @releases_changes SET change = 'changed'",
            "INSERT INTO @releases_differs VALUES ('shop', 1, 'orders', 'nodes', 0, 'shop.pay')",
        ],
        &[
            "UPDATE @releases_changes SET change = 'changed'",
            "INSERT INTO @releases_differs VALUES ('shop', 1, 'orders', 'nodes', 0, repeat('n', 64))",
        ],
        &[
            "UPDATE @releases_changes SET change = 'changed'",
            "INSERT INTO @releases_differs VALUES ('shop', 1, 'orders', 'kinds', 0, 'shop.pay')",
        ],
    ];

    hold(&cases.map(|texts| (texts, [Read, Read, Read, Read, Read, Read, Not])));
}

/// A call over a table, a column or a type that is not as releases' moves made it answers that what is kept cannot be read, each time it is asked, and so do the spaces.
///
/// Scenario: in a schema for each, which kept one deployment, another tool drops the ten tables; drops the schema; drops the column of the live revisions' digests; makes that of their workflows of bytes; lets a document be none, and writes none; and makes that of who made a deployment of whole numbers. Then the adapter is asked what [`answers`] asks, twice.
///
/// Expected behavior:
/// - the tables, and the schema: each call is unreadable;
/// - each of the two columns of the live revisions: what is live, the workflows, the live revision of `orders` and the keep are unreadable;
/// - the document: what is live and the revision are unreadable;
/// - who made a deployment: the keep and the deployment are unreadable;
/// - every other call answers, and the second time each answers as the first.
#[test]
fn a_call_over_what_is_not_as_the_moves_made_it_is_unreadable_each_time() {
    let cases: [Case; 6] = [
        (
            &[
                "DROP TABLE @releases_differs, @releases_changed_to, @releases_changes, @releases_evidence, @releases_labels, @releases_made, @releases_live, @releases_manifests, @releases_revisions, @releases_deployments",
            ],
            [Not; 7],
        ),
        (&["DROP SCHEMA # CASCADE"], [Not; 7]),
        (
            &["ALTER TABLE @releases_live DROP COLUMN digest"],
            [Not, Read, Not, Not, Read, Not, Read],
        ),
        (
            &[
                "ALTER TABLE @releases_live DROP CONSTRAINT releases_live_space_workflow_digest_fkey",
                "ALTER TABLE @releases_live ALTER workflow TYPE bytea USING ''",
            ],
            [Not, Read, Not, Not, Read, Not, Read],
        ),
        (
            &[
                "ALTER TABLE @releases_revisions ALTER document DROP NOT NULL",
                "UPDATE @releases_revisions SET document = NULL",
            ],
            [Not, Not, Read, Read, Read, Read, Read],
        ),
        (
            &["ALTER TABLE @releases_made ALTER made_by TYPE bigint USING 1"],
            [Read, Read, Read, Read, Read, Not, Not],
        ),
    ];
    for (texts, expected) in cases {
        let Some(place) = database("not_as_made") else {
            return;
        };
        run(async {
            let (pool, tables) = store(&place).await;
            let made = revision("orders", 1, "{}", &["{}"]);
            tables.keep(&shop(), &over(0, &[&made])).await.unwrap();
            planted(&place, &pool, texts).await;

            assert_eq!(answers(&tables).await, expected, "{texts:?}");
            assert_eq!(answers(&tables).await, expected, "{texts:?}, again");
        });
    }
}
