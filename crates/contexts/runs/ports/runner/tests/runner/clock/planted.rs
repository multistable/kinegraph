// SPDX-License-Identifier: Apache-2.0
//! Clocks that the test moves, each planted with a fault, or right on a host that stalls, and the driver that gives each to the clock's suite.

use std::future::{Future, pending, poll_fn, ready};
use std::sync::{Mutex, PoisonError};
use std::task::{Poll, Waker};
use std::time::Duration;

use kinegraph_runner::Clock;
use kinegraph_runner::clock::Driver;
use runs::Instant;

use super::at;
use crate::moved::MovedClock;

/// A fault that a clock is planted with.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fault {
    /// Its wait ends on its first poll, whatever its instant.
    Early,
    /// Its wait of an instant that had not come when it was asked for never ends.
    Never,
    /// It reads one second ahead of the wall.
    Ahead,
    /// Its wait ends by a count of its own, which the driver moves while the wall stays where it stood.
    OwnCount,
    /// Its wait ends a second after its instant, also where its instant had come when it was asked for.
    Late,
    /// Its wait ends a nanosecond after its instant, also where its instant had come when it was asked for.
    JustLate,
    /// Its wait of an instant that had not come when it was asked for wakes its task at each poll and never ends.
    Restless,
    /// Its wait ends at its second poll, whatever the wall, where its instant had not come at its first.
    SecondPoll,
    /// Its wait ends half a second before its instant.
    HalfEarly,
    /// Its wait ends a tenth of a second before its instant.
    TenthEarly,
    /// Its wait sleeps once, from when it is asked for, the lesser of the time left and one second, and never reads the wall again.
    Capped,
    /// Its wait sleeps once, from its first poll, the lesser of the time left and one second, and never reads the wall again.
    CappedAtFirstPoll,
    /// Its wait reads the wall at each poll and keeps no waker, so no move wakes the task that awaits it.
    NoWake,
    /// Its wait reads the wall at each poll and wakes its task at its first poll, and never again.
    WakesAtFirstPoll,
    /// It keeps one waker for all its waits, that of the last poll of any wait that did not end, and a move wakes it where the move reaches that wait's instant.
    OneWaker,
    /// Its wait of an instant that was past when it was asked for never ends.
    PastHangs,
    /// None: it is right, on a host that stalls, so that the wall stands 1.1 seconds later after each read of `now`, and letting the clock come to an instant never sets the wall back.
    Stalled,
}

/// A clock that the test moves, planted with a fault where one is given, and the driver that gives it to the suite.
pub(super) struct Planted {
    /// The wall, where the test moved it.
    wall: MovedClock,
    /// The count by which an [`Fault::OwnCount`] clock's wait ends.
    count: MovedClock,
    /// The one waker of an [`Fault::OneWaker`] clock, with the instant of the wait whose poll gave it.
    one: Mutex<Option<(Instant, Waker)>>,
    /// The fault, none for a clock that the test moves as it is.
    fault: Option<Fault>,
}

impl Planted {
    /// Returns a clock that the test moves, at [`at`]`(0)`, with `fault` where one is given.
    pub(super) fn new(fault: Option<Fault>) -> Self {
        Self {
            wall: MovedClock::new(at(0)),
            count: MovedClock::new(at(0)),
            one: Mutex::new(None),
            fault,
        }
    }
}

impl Clock for Planted {
    fn now(&self) -> Instant {
        let wall = self.wall.now();
        match self.fault {
            Some(Fault::Ahead) => wall.later_by(Duration::from_secs(1)),
            Some(Fault::Stalled) => {
                self.wall
                    .move_to(wall.later_by(Duration::from_millis(1100)));
                wall
            }
            Some(
                Fault::Early
                | Fault::Never
                | Fault::OwnCount
                | Fault::Late
                | Fault::JustLate
                | Fault::Restless
                | Fault::SecondPoll
                | Fault::HalfEarly
                | Fault::TenthEarly
                | Fault::Capped
                | Fault::CappedAtFirstPoll
                | Fault::NoWake
                | Fault::WakesAtFirstPoll
                | Fault::OneWaker
                | Fault::PastHangs,
            )
            | None => wall,
        }
    }

    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
        let asked = self.wall.now();
        let fault = self.fault;
        let wall = self.wall.until(at);
        let count = self.count.until(at);
        let late = self.wall.until(at.later_by(Duration::from_secs(1)));
        let just_late = self.wall.until(at.later_by(Duration::from_nanos(1)));
        let capped = self
            .wall
            .until(at.min(asked.later_by(Duration::from_secs(1))));
        let (moved, one) = (&self.wall, &self.one);
        async move {
            match fault {
                Some(Fault::Early) => {}
                Some(Fault::Never) if asked < at => pending().await,
                Some(Fault::PastHangs) if at < asked => pending().await,
                Some(Fault::OwnCount) => count.await,
                Some(Fault::Late) => late.await,
                Some(Fault::JustLate) => just_late.await,
                Some(Fault::Restless) if asked < at => restless().await,
                Some(Fault::Capped) => capped.await,
                Some(Fault::CappedAtFirstPoll) => {
                    let polled = moved.now();
                    moved
                        .until(at.min(polled.later_by(Duration::from_secs(1))))
                        .await;
                }
                Some(Fault::SecondPoll) => second_poll(moved, at).await,
                Some(Fault::HalfEarly) => early_by(moved, at, Duration::from_millis(500)).await,
                Some(Fault::TenthEarly) => early_by(moved, at, Duration::from_millis(100)).await,
                Some(Fault::NoWake) => reading_the_wall(moved, at).await,
                Some(Fault::WakesAtFirstPoll) => wakes_at_first_poll(moved, at).await,
                Some(Fault::OneWaker) => one_waker(moved, one, at).await,
                Some(
                    Fault::Never
                    | Fault::Ahead
                    | Fault::Restless
                    | Fault::PastHangs
                    | Fault::Stalled,
                )
                | None => {
                    wall.await;
                }
            }
        }
    }
}

impl Driver for Planted {
    type Clock = Self;

    fn clock(&self) -> &Self {
        self
    }

    fn wall(&self) -> Instant {
        self.wall.now()
    }

    fn come_to(&self, at: Instant) -> impl Future<Output = ()> {
        match self.fault {
            Some(Fault::OwnCount) => self.count.move_to(at),
            Some(Fault::Stalled) => self.wall.move_to(at.max(self.wall.now())),
            Some(Fault::OneWaker) => {
                self.wall.move_to(at);
                let reached = (self.one.lock().unwrap_or_else(PoisonError::into_inner))
                    .take_if(|(due, _)| *due <= at);
                if let Some((_, waker)) = reached {
                    waker.wake();
                }
            }
            Some(
                Fault::Early
                | Fault::Never
                | Fault::Ahead
                | Fault::Late
                | Fault::JustLate
                | Fault::Restless
                | Fault::SecondPoll
                | Fault::HalfEarly
                | Fault::TenthEarly
                | Fault::Capped
                | Fault::CappedAtFirstPoll
                | Fault::NoWake
                | Fault::WakesAtFirstPoll
                | Fault::PastHangs,
            )
            | None => self.wall.move_to(at),
        }
        ready(())
    }
}

/// Returns a wait on `wall` that ends at its first poll where `at` has come, and otherwise at its second, waking its task at its first.
fn second_poll(wall: &MovedClock, at: Instant) -> impl Future<Output = ()> {
    let mut polled = false;
    poll_fn(move |context| {
        if polled || wall.now() >= at {
            Poll::Ready(())
        } else {
            polled = true;
            context.waker().wake_by_ref();
            Poll::Pending
        }
    })
}

/// Returns a wait that wakes its task at each poll and never ends.
fn restless() -> impl Future<Output = ()> {
    poll_fn(|context| {
        context.waker().wake_by_ref();
        Poll::Pending
    })
}

/// Returns a wait on `wall` that ends `by` before `at`, waking its task at each poll before then.
fn early_by(wall: &MovedClock, at: Instant, by: Duration) -> impl Future<Output = ()> {
    poll_fn(move |context| {
        if wall.now().later_by(by) >= at {
            Poll::Ready(())
        } else {
            context.waker().wake_by_ref();
            Poll::Pending
        }
    })
}

/// Returns a wait on `wall` that reads it at each poll, ends at a poll where `at` has come, and keeps no waker.
fn reading_the_wall(wall: &MovedClock, at: Instant) -> impl Future<Output = ()> {
    poll_fn(move |_| {
        if wall.now() >= at {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
}

/// Returns a wait on `wall` that reads it at each poll, ends at a poll where `at` has come, and keeps no waker, but wakes its task at its first poll, and never again.
fn wakes_at_first_poll(wall: &MovedClock, at: Instant) -> impl Future<Output = ()> {
    let mut polled = false;
    poll_fn(move |context| {
        if wall.now() >= at {
            return Poll::Ready(());
        }
        if !polled {
            polled = true;
            context.waker().wake_by_ref();
        }
        Poll::Pending
    })
}

/// Returns a wait on `wall` that ends at a poll where `at` has come, and otherwise keeps its waker, with `at`, in `one`, in place of whatever waker of any wait it held.
fn one_waker<'a>(
    wall: &'a MovedClock,
    one: &'a Mutex<Option<(Instant, Waker)>>,
    at: Instant,
) -> impl Future<Output = ()> + 'a {
    poll_fn(move |context| {
        if wall.now() >= at {
            return Poll::Ready(());
        }
        let mut one = one.lock().unwrap_or_else(PoisonError::into_inner);
        *one = Some((at, context.waker().clone()));
        Poll::Pending
    })
}
