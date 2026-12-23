// SPDX-License-Identifier: Apache-2.0
//! Comparing a deployment's `after` with the space's last number and keeping it are one step: of two kept at once over one `after`, through two connections to one database, one is kept and the other has moved.

use std::num::NonZeroU32;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use access::Space;
use at_once::at_once;
use kept_deployments::{KeptDeployments, NotKept};
use kinegraph_releases_sqlite::Tables;

use crate::files::{PATIENT, connection, database, over, revision};

/// How many of the others a keeper waits on to let go of the write lock: the third connection, and the other keeper.
const OTHERS: usize = 2;

/// How many of the three connections have let go of the write lock, told to each keeper that waits for it as it changes.
///
/// A keeper that SQLite answers busy waits for one more to have let go and then tries again, so its wait is counted in those that let go and not on the clock: however slow the disk, it waits as long as another holds the lock, and where both others have let go and it is still answered busy, it waits on what never comes, and is answered busy at once.
#[derive(Default)]
struct LetGo {
    /// How many have let go.
    count: Mutex<usize>,
    /// Told each time that one more has let go.
    told: Condvar,
}

impl LetGo {
    /// Counts one more that has let go, and tells each keeper that waits.
    fn one_more(&self) {
        *self.count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.told.notify_all();
    }

    /// Waits, for a keeper that has seen `seen` let go at its last try, until one more has, and returns how many have; or returns `None` where both others had let go already.
    fn next(&self, seen: usize) -> Option<usize> {
        let count = self.count.lock().unwrap_or_else(PoisonError::into_inner);
        if *count == seen && seen >= OTHERS {
            return None;
        }
        let count = (self.told.wait_while(count, |count| *count == seen))
            .unwrap_or_else(PoisonError::into_inner);
        Some(*count)
    }
}

/// Counts one more that has let go as it is dropped: as its keeper's keep returns, or as the keeper unwinds from a panic, so that the other keeper never waits on one that is gone.
struct Counted(Arc<LetGo>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.one_more();
    }
}

/// Two deployments kept at once over one `after` make one deployment.
///
/// Scenario: a third connection holds the write lock of a new database while two adapters, each with its own connection to it, each keep a deployment over none in one space, on two threads; once each waits for the lock, or has answered, the third lets it go. A keeper that is answered busy tries again once another has let go of the lock, as `LetGo` counts them.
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
    let let_go = Arc::new(LetGo::default());

    let keepers: Vec<_> = (1..=2)
        .map(|byte| {
            let waits = Arc::new(AtomicBool::new(false));
            let waiting = Arc::clone(&waits);
            let mut own = connection(&path, PATIENT);
            let told = Arc::clone(&let_go);
            let mut seen = 0;
            own.busy_handler(Some(move |_| {
                waiting.store(true, Ordering::SeqCst);
                told.next(seen).inspect(|&count| seen = count).is_some()
            }))
            .unwrap();
            let tables = Tables::new(own);
            let space = space.clone();
            let made = revision("orders", byte, "{}", &[]);
            let done = Arc::clone(&let_go);
            let keeper = thread::spawn(move || {
                let _counted = Counted(done);
                at_once(tables.keep(&space, &over(0, &[&made])))
            });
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
    let_go.one_more();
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
