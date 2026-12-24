// SPDX-License-Identifier: Apache-2.0
//! A clock that the test moves: its instant is where the test last moved it, forward or back, and a wait on it ends once a move has reached the wait's instant. It is this port's tests' own, and runs' `start`'s tests and the runner's tests include this file by its path, as a port's own adapter is included by the tests of what calls the port.
//!
//! A move wakes every wait whose instant it reaches, each once, and leaves the others. A wait checks the clock's instant at each poll, so one that was woken and is polled after the clock went back waits again, and the next move that reaches its instant wakes it. A wait that is dropped before a move reaches it leaves its waker behind until then, which wakes nothing.

use std::collections::BTreeMap;
use std::future::{Future, poll_fn};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Poll, Waker};

use kinegraph_runner::Clock;
use runs::Instant;

/// A clock that the test moves.
pub(crate) struct MovedClock {
    /// Where the clock stands, and what waits on it.
    held: Mutex<Waits>,
}

/// Where a clock that the test moves stands, and the waits on it that have not ended.
struct Waits {
    /// The clock's instant.
    now: Instant,
    /// The number that the next wait is given.
    next: u64,
    /// Each wait that was polled and has not ended, by its number: its instant, and the waker of its last poll.
    waiting: BTreeMap<u64, (Instant, Waker)>,
}

impl MovedClock {
    /// Returns a clock that stands at `at` until the test moves it.
    pub(crate) const fn new(at: Instant) -> Self {
        Self {
            held: Mutex::new(Waits {
                now: at,
                next: 0,
                waiting: BTreeMap::new(),
            }),
        }
    }

    /// Moves the clock to `at`, forward or back, and wakes each wait whose instant is at or before it, once.
    pub(crate) fn move_to(&self, at: Instant) {
        let due: Vec<Waker> = {
            let mut waits = self.waits();
            waits.now = at;
            let reached: Vec<u64> = (waits.waiting.iter())
                .filter(|(_, (instant, _))| *instant <= at)
                .map(|(number, _)| *number)
                .collect();
            (reached.iter())
                .filter_map(|number| waits.waiting.remove(number))
                .map(|(_, waker)| waker)
                .collect()
        };
        due.into_iter().for_each(Waker::wake);
    }

    /// Returns what the clock holds. A test that panicked while it held it left nothing half written, so what it left is read as it stands.
    fn waits(&self) -> MutexGuard<'_, Waits> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Clock for MovedClock {
    fn now(&self) -> Instant {
        self.waits().now
    }

    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
        let number = {
            let mut waits = self.waits();
            waits.next += 1;
            waits.next
        };
        poll_fn(move |context| {
            let mut waits = self.waits();
            if waits.now >= at {
                waits.waiting.remove(&number);
                Poll::Ready(())
            } else {
                waits.waiting.insert(number, (at, context.waker().clone()));
                Poll::Pending
            }
        })
    }
}
