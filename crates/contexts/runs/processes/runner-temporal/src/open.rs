// SPDX-License-Identifier: Apache-2.0
//! What a run's program has open, its activities and its timers, each taken in the order in which Temporal's library ends it (Temporal runner §3).
//!
//! Temporal's library ends what a program waits on as it reads a task's history, in the order of the history, and wakes each as it ends it; it then polls the program. [`Open`] polls first what was woken first, and so hands the program what ended in that order. It never wakes the program itself: each wake that reaches the program is one of Temporal's library, as the library asks of a program, which fails the task of one that something else wakes (as `FuturesUnordered` of `futures-util` does, which wakes its own task once it has polled each of what it holds).

use std::collections::{BTreeMap, VecDeque};
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};

/// What a program has open, each taken in the order in which it was woken.
pub(crate) struct Open<T> {
    /// Each that is open, by its number.
    held: BTreeMap<u64, Pin<Box<dyn Future<Output = T>>>>,
    /// The number of the next that is opened.
    next: u64,
    /// The numbers of those to poll, in the order in which each was opened or woken.
    woken: Arc<Woken>,
}

/// The numbers of what was woken, in their order, and the waker of the program's last poll, which each wake passes on.
#[derive(Default)]
struct Woken {
    /// The numbers, in the order in which each was opened or woken.
    numbers: Mutex<VecDeque<u64>>,
    /// The waker of the program's last poll.
    program: Mutex<Option<Waker>>,
}

/// The waker of one that is open: it notes the number, and wakes the program.
struct WakerOf {
    /// The number of what it wakes.
    number: u64,
    /// Where the number is noted.
    woken: Arc<Woken>,
}

impl Wake for WakerOf {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        let woken = &self.woken;
        (woken.numbers.lock().unwrap_or_else(PoisonError::into_inner)).push_back(self.number);
        let program = woken.program.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(program) = program.as_ref() {
            program.wake_by_ref();
        }
    }
}

impl<T> Open<T> {
    /// Returns an empty one.
    pub(crate) fn new() -> Self {
        Self {
            held: BTreeMap::new(),
            next: 0,
            woken: Arc::default(),
        }
    }

    /// Opens `future`, which is polled at the next [`Open::next`].
    pub(crate) fn push(&mut self, future: Pin<Box<dyn Future<Output = T>>>) {
        let number = self.next;
        self.next = self.next.saturating_add(1);
        self.held.insert(number, future);
        let woken = &self.woken;
        (woken.numbers.lock().unwrap_or_else(PoisonError::into_inner)).push_back(number);
    }

    /// Returns what ends first of what is open, polling what was opened or woken in that order; none where nothing is open.
    pub(crate) async fn next(&mut self) -> Option<T> {
        poll_fn(|context| self.poll_next(context)).await
    }

    /// Polls what was opened or woken, in that order, until one ends.
    fn poll_next(&mut self, context: &Context<'_>) -> Poll<Option<T>> {
        *self
            .woken
            .program
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(context.waker().clone());
        loop {
            if self.held.is_empty() {
                return Poll::Ready(None);
            }
            let first = (self
                .woken
                .numbers
                .lock()
                .unwrap_or_else(PoisonError::into_inner))
            .pop_front();
            let Some(number) = first else {
                return Poll::Pending;
            };
            let Some(future) = self.held.get_mut(&number) else {
                continue;
            };
            let waker = Waker::from(Arc::new(WakerOf {
                number,
                woken: Arc::clone(&self.woken),
            }));
            if let Poll::Ready(ended) = future.as_mut().poll(&mut Context::from_waker(&waker)) {
                self.held.remove(&number);
                return Poll::Ready(Some(ended));
            }
        }
    }
}
