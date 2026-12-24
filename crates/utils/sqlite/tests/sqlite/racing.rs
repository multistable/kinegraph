// SPDX-License-Identifier: Apache-2.0
//! What the tests of the adapters over SQLite share of two calls made at once, and of a call made from inside another's transaction: a third connection that holds the write lock until both racers wait for it, with the count of those that let it go, and the call that another adapter makes once a connection has run a count of SQLite's instructions. It stands once, here, and the adapters' tests include it by its path, naming SQLite's crate `kinegraph_sqlite` and including `files.rs` as `shared`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;

use kinegraph_sqlite::{Connection, open};

use crate::shared::PATIENT;

/// How many of the others a racer waits on to let go of the write lock: the third connection, and the other racer.
const OTHERS: usize = 2;

/// How many of the three connections have let go of the write lock, told to each racer that waits for it as it changes.
///
/// A racer that SQLite answers busy waits for one more to have let go and then tries again, so its wait is counted in those that let go and not on the clock: however slow the disk, it waits as long as another holds the lock, and where both others have let go and it is still answered busy, it waits on what never comes, and is answered busy at once.
#[derive(Default)]
struct LetGo {
    /// How many have let go.
    count: Mutex<usize>,
    /// Told each time that one more has let go.
    told: Condvar,
}

impl LetGo {
    /// Counts one more that has let go, and tells each racer that waits.
    fn one_more(&self) {
        *self.count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
        self.told.notify_all();
    }

    /// Waits, for a racer that has seen `seen` let go at its last try, until one more has, and returns how many have; or returns `None` where both others had let go already.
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

/// Counts one more that has let go as it is dropped: as its racer's call returns, or as the racer unwinds from a panic, so that the other racer never waits on one that is gone.
struct Counted(Arc<LetGo>);

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.one_more();
    }
}

/// Runs `first` and `second`, each over an adapter that `adapter` makes of a connection of its own to the database at `path`, on two threads, while a third connection holds the write lock; once each waits for the lock, or has answered, the third lets it go. Returns their answers, in their order.
pub(crate) fn raced<A: Send + 'static, T: Send + 'static>(
    path: &Path,
    adapter: impl Fn(Connection) -> A,
    first: impl FnOnce(&A) -> T + Send + 'static,
    second: impl FnOnce(&A) -> T + Send + 'static,
) -> (T, T) {
    let gate = open(path, PATIENT).unwrap();
    gate.execute_batch("BEGIN IMMEDIATE").unwrap();
    let let_go = Arc::new(LetGo::default());
    let racer = |call: Box<dyn FnOnce(&A) -> T + Send>| {
        let waits = Arc::new(AtomicBool::new(false));
        let waiting = Arc::clone(&waits);
        let mut own = open(path, PATIENT).unwrap();
        let told = Arc::clone(&let_go);
        let mut seen = 0;
        own.busy_handler(Some(move |_| {
            waiting.store(true, Ordering::SeqCst);
            told.next(seen).inspect(|&count| seen = count).is_some()
        }))
        .unwrap();
        let tables = adapter(own);
        let done = Arc::clone(&let_go);
        let running = thread::spawn(move || {
            let _counted = Counted(done);
            call(&tables)
        });
        (running, waits)
    };
    let racers = [racer(Box::new(first)), racer(Box::new(second))];
    while !racers
        .iter()
        .all(|(racer, waits)| waits.load(Ordering::SeqCst) || racer.is_finished())
    {
        thread::yield_now();
    }
    gate.execute_batch("COMMIT").unwrap();
    let_go.one_more();
    let [(first, _), (second, _)] = racers;
    (first.join().unwrap(), second.join().unwrap())
}

/// Where the other adapter's answer is put: none until it is made, and none where it never is.
pub(crate) struct Inside<R>(Arc<Mutex<Option<R>>>);

impl<R> Inside<R> {
    /// Returns what the other adapter answered, or none where it never made its call.
    pub(crate) fn answered(&self) -> Option<R> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }
}

/// Has `call` made, through another adapter, once `own` has run `at` of SQLite's instructions, from inside whichever call `own` then runs; and returns where its answer is put.
pub(crate) fn inside<R: Send + 'static>(
    own: &mut Connection,
    at: usize,
    call: impl FnOnce() -> Option<R> + Send + 'static,
) -> Inside<R> {
    let inside = Inside(Arc::new(Mutex::new(None)));
    let told = Arc::clone(&inside.0);
    let instructions = AtomicUsize::new(0);
    let mut call = Some(call);
    own.progress_handler(
        1,
        Some(move || {
            if instructions.fetch_add(1, Ordering::SeqCst) + 1 == at
                && let Some(call) = call.take()
            {
                let kept = call();
                *told.lock().unwrap_or_else(PoisonError::into_inner) = kept;
            }
            false
        }),
    )
    .unwrap();
    inside
}
