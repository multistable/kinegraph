// SPDX-License-Identifier: Apache-2.0
//! A keep is one step: of two kept at once over one `after`, through two connections of one pool, one is kept and the other has moved; and nothing of a keep is there for another before all of it is.

use std::num::NonZeroU32;

use kept_deployments::{KeptDeployments, LiveKept, NotKept};
use postgres::Pool;

use crate::place::{both, database, row, run};
use crate::store::{over, revision, shop, store};
use crate::waiting::{committed, standing, waited_on};

/// Two deployments kept at once over one `after` make one deployment.
///
/// Scenario: a transaction of another's holds the table of the deployments so that it is read and not written; the adapter, over a pool of two connections, is asked to keep two deployments over none in one space, at once, each of a revision of `orders`; once both wait to write their number, each having read that the space has none, the table is let go.
///
/// Expected behavior:
/// - one is kept as the space's first, and the other is answered as moved;
/// - the space then has one deployment, its last numbered 1, and one live revision, that of the one kept.
#[test]
fn of_two_kept_at_once_over_one_number_one_is_kept_and_the_other_has_moved() {
    let Some(place) = database("one_step") else {
        return;
    };
    run(async {
        let (pool, tables) = store(&place).await;
        let deployments = place.schema.table("releases_deployments");
        let other = Pool::new(&place).unwrap();
        let holder = standing(
            &other,
            &[&format!("LOCK TABLE {deployments} IN SHARE MODE")],
        )
        .await;
        let space = shop();
        let made = [1, 2].map(|byte| revision("orders", byte, "{}", &[]));
        let [one, two] = made.each_ref().map(|made| over(0, &[made]));

        let (answers, let_go) = both(
            Box::pin(both(
                Box::pin(tables.keep(&space, &one)),
                Box::pin(tables.keep(&space, &two)),
            )),
            Box::pin(async { committed(waited_on(holder, 2).await, &[]).await }),
        )
        .await;

        assert_eq!(let_go, Ok(()));
        let kept = match answers {
            (Ok(NonZeroU32::MIN), Err(NotKept::Moved)) => &made[0],
            (Err(NotKept::Moved), Ok(NonZeroU32::MIN)) => &made[1],
            _ => panic!("one kept as the first and one moved, not {answers:?}"),
        };
        let count: i64 = row(&pool, &format!("SELECT count(*) FROM {deployments}"))
            .await
            .get(0);
        assert_eq!(count, 1);
        assert_eq!(
            tables.live(&space).await,
            Ok(LiveKept {
                last: Some(NonZeroU32::MIN),
                revisions: vec![kept.clone()],
            })
        );
    });
}

/// Nothing of a keep is there for another until all of it is: its number is not, though it is taken before the rest is written.
///
/// Scenario: a transaction of another's holds the table of the live revisions so that it is read and not written; the adapter is asked to keep a deployment, and once the keep waits to write its live revision, its number taken, what is live is asked; then the table is let go, and what is live is asked again.
///
/// Expected behavior:
/// - while the keep waits, the space has no deployment and no live revision;
/// - the keep is kept as the space's first, and the space then has it and its revision.
#[test]
fn nothing_of_a_keep_is_read_before_all_of_it_is_kept() {
    let Some(place) = database("part_way") else {
        return;
    };
    run(async {
        let (_, tables) = store(&place).await;
        let live = place.schema.table("releases_live");
        let other = Pool::new(&place).unwrap();
        let holder = standing(&other, &[&format!("LOCK TABLE {live} IN SHARE MODE")]).await;
        let space = shop();
        let made = revision("orders", 1, "{}", &["{}"]);
        let deployment = over(0, &[&made]);

        let (kept, meanwhile) = both(
            Box::pin(tables.keep(&space, &deployment)),
            Box::pin(async {
                let holder = waited_on(holder, 1).await;
                let meanwhile = tables.live(&space).await;
                committed(holder, &[]).await.unwrap();
                meanwhile
            }),
        )
        .await;

        assert_eq!(
            meanwhile,
            Ok(LiveKept {
                last: None,
                revisions: Vec::new(),
            })
        );
        assert_eq!(kept, Ok(NonZeroU32::MIN));
        assert_eq!(
            tables.live(&space).await,
            Ok(LiveKept {
                last: Some(NonZeroU32::MIN),
                revisions: vec![made],
            })
        );
    });
}
