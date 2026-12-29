// SPDX-License-Identifier: Apache-2.0
//! What the adapter reads of a deployment that has its number and no row of who made it, as a build of releases' first move alone kept one: no deployment, since a release before the first promises nothing of what an earlier build kept (versions, its opening).

use std::num::NonZeroU32;
use std::sync::Arc;

use kept_deployments::{KeptDeployments, LiveKept};
use kinegraph_releases_postgres::Tables;
use postgres::Pool;

use crate::kept::over;
use crate::place::{database, moving, run, said_to};
use crate::store::{moves, shop};

/// A deployment that has its number and no row of who made it is read back as none, and its number stays taken.
///
/// Scenario: in a schema, releases' first move is made, and the number 1 is written in `shop` with nothing beside it; then releases' second move is made, and the adapter is asked for deployment 1, what is live, and to keep a deployment over 1.
///
/// Expected behavior:
/// - deployment 1 is none;
/// - what is live has 1 as its last number;
/// - the keep over 1 is kept, as number 2, and is read back.
#[test]
fn a_deployment_with_no_row_of_who_made_it_reads_as_none() {
    let Some(place) = database("older") else {
        return;
    };
    run(async {
        let pool = Arc::new(Pool::new(&place).unwrap());
        let moves = moves(&place.schema);
        moving(&pool, &place.schema, &[&moves[0]]).await.unwrap();
        let deployments = place.schema.table("releases_deployments");
        said_to(
            &pool,
            &[&format!("INSERT INTO {deployments} VALUES ('shop', 1)")],
        )
        .await;
        moving(&pool, &place.schema, &[&moves[0], &moves[1]])
            .await
            .unwrap();
        let tables = Tables::new(pool);
        let (first, second) = (NonZeroU32::MIN, NonZeroU32::new(2).unwrap());

        let old = tables.deployment(&shop(), first).await;
        let live = tables.live(&shop()).await;
        let kept = tables.keep(&shop(), &over(1, &[])).await;
        let read = tables.deployment(&shop(), second).await.unwrap();

        assert_eq!(old, Ok(None));
        assert_eq!(
            live,
            Ok(LiveKept {
                last: Some(first),
                revisions: Vec::new(),
            })
        );
        assert_eq!(kept, Ok(second));
        assert_eq!(read.map(|deployment| deployment.number), Some(second));
    });
}
