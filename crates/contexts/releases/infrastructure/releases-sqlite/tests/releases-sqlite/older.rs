// SPDX-License-Identifier: Apache-2.0
//! What the adapter reads of a deployment kept by a build before deployments were kept whole, whose number alone was kept: no deployment, since a release before the first promises nothing of what an earlier build kept (versions, its opening).

use std::num::NonZeroU32;

use access::Space;
use at_once::at_once;
use kept_deployments::{KeptDeployments, LiveKept};
use kinegraph_releases_sqlite::{KEEP_DEPLOYMENTS, MAKE_TABLES, Tables};
use sqlite::{forward, memory};

use crate::files::over;

/// A deployment kept before deployments were kept whole is read back as none, though its number stays taken.
///
/// Scenario: in a database in memory, releases' first move is made, and deployment 1 of `shop` is kept by SQL as a build of that move alone kept one, its number alone; then releases' second move is made, and the adapter is asked for deployment 1, what is live, and to keep a deployment over 1.
///
/// Expected behavior:
/// - deployment 1 is none;
/// - what is live has 1 as its last number;
/// - the keep over 1 is kept, as number 2, and is read back.
#[test]
fn a_deployment_kept_before_deployments_were_kept_whole_reads_as_none() {
    let mut connection = memory().unwrap();
    forward(&mut connection, &[MAKE_TABLES]).unwrap();
    connection
        .execute_batch("INSERT INTO releases_deployments (space, number) VALUES ('shop', 1);")
        .unwrap();
    forward(&mut connection, &[MAKE_TABLES, KEEP_DEPLOYMENTS]).unwrap();
    let tables = Tables::new(connection);
    let space: Space = "shop".parse().unwrap();
    let first = NonZeroU32::MIN;
    let second = NonZeroU32::new(2).unwrap();

    let old = at_once(tables.deployment(&space, first));
    let live = at_once(tables.live(&space));
    let kept = at_once(tables.keep(&space, &over(1, &[])));
    let read = at_once(tables.deployment(&space, second)).unwrap().unwrap();

    assert_eq!(old, Some(Ok(None)));
    assert_eq!(
        live,
        Some(Ok(LiveKept {
            last: Some(first),
            revisions: Vec::new(),
        }))
    );
    assert_eq!(kept, Some(Ok(second)));
    assert_eq!(read.map(|deployment| deployment.number), Some(second));
}
