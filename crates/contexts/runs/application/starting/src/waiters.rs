// SPDX-License-Identifier: Apache-2.0
//! [`Waiters`]: the held `read`s that wait for a run's record to pass a number, and what a runner tells of each write that moved a record (API §6).

use std::collections::BTreeMap;
use std::future::Future;
use std::num::NonZeroU64;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use access::Space;
use runs::RunId;

/// The held `read`s that wait, each for a run's record to pass a number. A runner tells it of each write that moved a record, by [`Waiters::moved`], and it wakes each that the write passed; one value serves runs' `read` and the runner.
#[derive(Debug, Default)]
pub struct Waiters {
    /// The waiters, and the number that the next is given.
    held: Mutex<Held>,
}

/// What [`Waiters`] holds.
#[derive(Debug, Default)]
struct Held {
    /// The number that the next waiter is given.
    next: u64,
    /// Each waiter that has not ended and was not dropped, by its number.
    waiting: BTreeMap<u64, Waiting>,
}

/// A held `read` that waits.
#[derive(Debug)]
struct Waiting {
    /// The space of its run.
    space: Space,
    /// Its run.
    run: RunId,
    /// The number that the record is to pass.
    after: NonZeroU64,
    /// Whether a write has passed it.
    passed: bool,
    /// The waker of its last poll, where it was polled and not woken since.
    waker: Option<Waker>,
}

impl Waiters {
    /// Tells the waiters that the record of `run` in `space` was written at `number`, and wakes each that waits for that record to pass a number below it. It is called synchronously, after a write is kept, and never blocks: it marks each waiter that the write passed, under a lock that it holds for nothing else, and wakes it once the lock is let go; the held `read` reads the record again in its own task.
    pub fn moved(&self, space: &Space, run: &RunId, number: NonZeroU64) {
        let woken: Vec<Waker> = (self.held().waiting.values_mut())
            .filter(|waiting| {
                !waiting.passed
                    && waiting.after < number
                    && waiting.run == *run
                    && waiting.space == *space
            })
            .filter_map(|waiting| {
                waiting.passed = true;
                waiting.waker.take()
            })
            .collect();
        woken.into_iter().for_each(Waker::wake);
    }

    /// Returns a waiter, registered at once, that ends once a write of the record of `run` in `space` past `after` is told; it takes itself out when it ends or is dropped.
    pub(crate) fn wait(&self, space: &Space, run: &RunId, after: NonZeroU64) -> Waiter<'_> {
        let mut held = self.held();
        held.next += 1;
        let number = held.next;
        held.waiting.insert(
            number,
            Waiting {
                space: space.clone(),
                run: run.clone(),
                after,
                passed: false,
                waker: None,
            },
        );
        Waiter {
            waiters: self,
            number,
        }
    }

    /// Returns what the waiters hold. A caller that panicked while it held it left nothing half written, since each change is one step of the map, so what it left is read as it stands.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A held `read`'s waiter: it ends once a write that passes its number is told.
pub(crate) struct Waiter<'a> {
    /// The waiters that it is registered with.
    waiters: &'a Waiters,
    /// Its number among them.
    number: u64,
}

impl Future for Waiter<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let mut held = self.waiters.held();
        match held.waiting.get_mut(&self.number) {
            Some(waiting) if !waiting.passed => {
                waiting.waker = Some(context.waker().clone());
                Poll::Pending
            }
            Some(_) | None => Poll::Ready(()),
        }
    }
}

impl Drop for Waiter<'_> {
    fn drop(&mut self) {
        self.waiters.held().waiting.remove(&self.number);
    }
}
