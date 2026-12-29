// SPDX-License-Identifier: Apache-2.0
//! A keep is one step: of two kept at once over one `after`, through two connections of one pool, one is kept and the other has moved; nothing of a keep is there for another before all of it is; and one that has moved leaves its connection clean.

use std::num::{NonZeroU32, NonZeroUsize};
use std::sync::Arc;

use kept_deployments::{KeptDeployments, LiveKept, NotKept};
use kinegraph_releases_postgres::Tables;
use postgres::Pool;

use crate::kept::{over, revision};
use crate::place::{both, database, process, row, run};
use crate::store::{shop, store};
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

/// A keep that has moved is rolled back and gives its connection back to the pool.
///
/// Scenario: a deployment is kept through a pool of one connection, whose process in the database is read; another is asked for over none, and the process of the pool's connection is read again.
///
/// Expected behavior:
/// - the second has moved;
/// - the pool's connection is served by the same process, so none was closed and made again.
#[test]
fn a_keep_that_has_moved_gives_its_connection_back() {
    let Some(mut place) = database("given_back") else {
        return;
    };
    run(async {
        store(&place).await;
        place.connections = NonZeroUsize::MIN;
        let pool = Arc::new(Pool::new(&place).unwrap());
        let tables = Tables::new(Arc::clone(&pool));
        let made = revision("orders", 1, "{}", &[]);
        tables.keep(&shop(), &over(0, &[&made])).await.unwrap();
        let (connection, before) = process(pool.take().await.unwrap()).await;
        drop(connection);

        let moved = tables.keep(&shop(), &over(0, &[&made])).await;

        let (_, after) = process(pool.take().await.unwrap()).await;
        assert_eq!((moved, after), (Err(NotKept::Moved), before));
    });
}
