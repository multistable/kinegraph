// SPDX-License-Identifier: Apache-2.0
//! What is live is read as of one state of the rows: a deployment that another commits between two statements of the read is not read in part.
//!
//! The other calls make no case here. `workflows`, `live_of` and `spaces` are one statement each; and what `revisions` and `deployment` read is never changed once it is kept, so that their later statements would read, of several states, only rows whose revision or whose deployment the first did not give, which they leave.

use std::num::NonZeroU32;

use kept_deployments::{KeptDeployments, LiveKept};
use postgres::Pool;

use crate::kept::{over, revision};
use crate::place::{both, database, run};
use crate::store::{shop, store};
use crate::waiting::{committed, standing, waited_on};

/// What is live is read as of one deployment, wherever in the read another deployment is committed.
///
/// Scenario: in a schema of its own for each of two tables, that of the live revisions, which the read's second statement reads first, and that of the manifests, which its third does, a deployment of `orders` with a manifest is kept; a transaction of another's holds the table so that it is not read; what is live is asked, and once the read waits for the table, the transaction writes a second deployment, whose number is 2 and whose live revision of `orders` is another, with a manifest of its own, and is committed.
///
/// Expected behavior:
/// - each time, what is live is the first deployment with its revision, its document and its manifest, as the space stood when the read began;
/// - asked again, it is the second with its own.
#[test]
fn what_is_live_is_read_as_of_one_deployment() {
    for held in ["releases_live", "releases_manifests"] {
        let Some(place) = database("one_state") else {
            return;
        };
        run(async {
            let (_, tables) = store(&place).await;
            let space = shop();
            let first = revision("orders", 1, "first", &["one"]);
            let second = revision("orders", 2, "second", &["two"]);
            tables.keep(&space, &over(0, &[&first])).await.unwrap();
            let table = |name| place.schema.table(name);
            let other = Pool::new(&place).unwrap();
            let lock = format!("LOCK TABLE {}", table(held));
            let holder = standing(&other, &[&lock]).await;
            let digest = second.digest.as_str();
            let writes = [
                format!(
                    "INSERT INTO {} VALUES ('shop', 2)",
                    table("releases_deployments")
                ),
                format!(
                    "INSERT INTO {} VALUES ('shop', 'orders', '{digest}', 'second')",
                    table("releases_revisions")
                ),
                format!(
                    "INSERT INTO {} VALUES ('shop', 'orders', '{digest}', 0, 'two')",
                    table("releases_manifests")
                ),
                format!("UPDATE {} SET digest = '{digest}'", table("releases_live")),
            ];

            let (read, written) = both(
                Box::pin(tables.live(&space)),
                Box::pin(async {
                    let holder = waited_on(holder, 1).await;
                    committed(holder, &writes.each_ref().map(String::as_str)).await
                }),
            )
            .await;
            let again = tables.live(&space).await;

            assert_eq!(written, Ok(()), "{held}");
            let of = |last, revision| {
                Ok(LiveKept {
                    last: NonZeroU32::new(last),
                    revisions: vec![revision],
                })
            };
            assert_eq!((read, again), (of(1, first), of(2, second)), "{held}");
        });
    }
}
