// SPDX-License-Identifier: Apache-2.0
//! Comparing a deployment's `after` with the space's last number and keeping it are one step: of two kept at once over one `after`, through two connections to one database, one is kept and the other has moved.

use std::num::NonZeroU32;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use access::Space;
use at_once::at_once;
use kept_deployments::{KeptDeployments, NotKept};
use kinegraph_releases_sqlite::Tables;

use crate::files::{PATIENT, connection, database, over, revision};

/// How many times a keeper tries again for the write lock, yielding its thread between tries, before it is answered busy: far more than the other's keep takes, and few enough that a keep that waits on what never comes fails the test rather than holding it.
const TRIES: i32 = 1_000_000;

/// Two deployments kept at once over one `after` make one deployment.
///
/// Scenario: a third connection holds the write lock of a new database while two adapters, each with its own connection to it, each keep a deployment over none in one space, on two threads; once each waits for the lock, or has answered, the third lets it go.
///
/// Expected behavior:
/// - one is kept as the space's first, and the other is answered as moved;
/// - the space then has one deployment, its last numbered 1, and one live revision.
#[test]
fn of_two_kept_at_once_over_one_number_one_is_kept_and_the_other_has_moved() {
    let path = database("one-step");
    let gate = connection(&path, PATIENT);
    gate.execute_batch("BEGIN IMMEDIATE").unwrap();
    let space: Space = "shop".parse().unwrap();

    let keepers: Vec<_> = (1..=2)
        .map(|byte| {
            let waits = Arc::new(AtomicBool::new(false));
            let waiting = Arc::clone(&waits);
            let mut own = connection(&path, PATIENT);
            own.busy_handler(Some(move |tries| {
                waiting.store(true, Ordering::SeqCst);
                thread::yield_now();
                tries < TRIES
            }))
            .unwrap();
            let tables = Tables::new(own);
            let space = space.clone();
            let made = revision("orders", byte, "{}", &[]);
            let keeper = thread::spawn(move || at_once(tables.keep(&space, &over(0, &[&made]))));
            (keeper, waits)
        })
        .collect();
    while !keepers
        .iter()
        .all(|(keeper, waits)| waits.load(Ordering::SeqCst) || keeper.is_finished())
    {
        thread::yield_now();
    }
    gate.execute_batch("COMMIT").unwrap();
    let answers: Vec<_> = keepers
        .into_iter()
        .map(|(keeper, _)| keeper.join().unwrap())
        .collect();

    let first = Some(Ok(NonZeroU32::MIN));
    let moved = Some(Err(NotKept::Moved));
    assert_eq!(
        (
            answers.iter().filter(|&answer| *answer == first).count(),
            answers.iter().filter(|&answer| *answer == moved).count(),
        ),
        (1, 1),
        "{answers:?}"
    );
    let deployments: i64 = gate
        .query_row("SELECT count(*) FROM releases_deployments", [], |row| {
            row.get(0)
        })
        .unwrap();
    let live = at_once(Tables::new(gate).live(&space)).unwrap().unwrap();
    assert_eq!(
        (deployments, live.last, live.revisions.len()),
        (1, Some(NonZeroU32::MIN), 1)
    );
}
