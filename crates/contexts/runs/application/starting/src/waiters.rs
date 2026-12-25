// SPDX-License-Identifier: Apache-2.0
//! [`Waiters`]: the held `read`s that wait, each for its run's record to pass a number (API §6), by their run, and what wakes them: a write of the run told by [`Waiters::moved`].

use std::collections::BTreeMap;
use std::future::Future;
use std::num::NonZeroU64;
use std::pin::Pin;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, Waker};

use access::Space;
use runs::RunId;

/// The held `read`s that wait, each for its run's record to pass a number, by their space and their run. [`Waiters::moved`] is told of a write that moved a record, and wakes each held `read` of that run that the write passed.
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
    /// Each waiter that is not dropped, by its space and its run, and then by its number; one that a write passed stays, marked, until its drop, and a run's entry goes with its last waiter.
    waiting: BTreeMap<(Space, RunId), BTreeMap<u64, Waiting>>,
}

/// A held `read` that waits.
#[derive(Debug)]
struct Waiting {
    /// The number that the record is to pass.
    after: NonZeroU64,
    /// Whether a write has passed it.
    passed: bool,
    /// The waker of its last poll, where it was polled and not woken since.
    waker: Option<Waker>,
}

impl Waiters {
    /// Is told that the record of `run` in `space` was written at `number`, and wakes each held `read` of that run whose `after` is below it, once. It does not await: it takes the one lock that every held `read`'s poll and drop take, reads the waiters of that run alone, marks each that the write passed, and wakes them once it has let the lock go; each held `read` then reads the record again in its own task.
    pub fn moved(&self, space: &Space, run: &RunId, number: NonZeroU64) {
        let woken: Vec<Waker> = {
            let mut held = self.held();
            let Some(waiting) = held.waiting.get_mut(&(space.clone(), run.clone())) else {
                return;
            };
            (waiting.values_mut())
                .filter(|waiting| !waiting.passed && waiting.after < number)
                .filter_map(|waiting| {
                    waiting.passed = true;
                    waiting.waker.take()
                })
                .collect()
        };
        woken.into_iter().for_each(Waker::wake);
    }

    /// Returns a waiter, registered at once, that ends once a write of the record of `run` in `space` past `after` is told; it takes itself out when it is dropped.
    pub(crate) fn wait(&self, space: &Space, run: &RunId, after: NonZeroU64) -> Waiter<'_> {
        let mut held = self.held();
        held.next += 1;
        let number = held.next;
        let of = (space.clone(), run.clone());
        (held.waiting.entry(of.clone()).or_default()).insert(
            number,
            Waiting {
                after,
                passed: false,
                waker: None,
            },
        );
        Waiter {
            waiters: self,
            of,
            number,
        }
    }

    /// Returns what the waiters hold, whatever a caller that panicked while it held it left: each waiter is among them whole or not at all, and a run left with no waiter is read as one that has none.
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A held `read`'s waiter: it ends once a write that passes its number is told.
pub(crate) struct Waiter<'a> {
    /// The waiters that it is registered with.
    waiters: &'a Waiters,
    /// The space and the run that it waits on.
    of: (Space, RunId),
    /// Its number among them.
    number: u64,
}

impl Future for Waiter<'_> {
    type Output = ();

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<()> {
        let mut held = self.waiters.held();
        let waiting = (held.waiting.get_mut(&self.of)).and_then(|of| of.get_mut(&self.number));
        match waiting {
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
        let mut held = self.waiters.held();
        if let Some(of) = held.waiting.get_mut(&self.of) {
            of.remove(&self.number);
            if of.is_empty() {
                held.waiting.remove(&self.of);
            }
        }
    }
}
