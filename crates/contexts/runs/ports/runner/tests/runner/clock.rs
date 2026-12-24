// SPDX-License-Identifier: Apache-2.0
//! The clock's suite over a clock that the test moves, which passes it, and over clocks planted with a fault, each of which breaks the clause that names it; and what a move of a clock that the test moves wakes.

use std::future::{Future, pending, poll_fn, ready};
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use at_once::at_once;
use kinegraph_runner::Clock;
use kinegraph_runner::clock::{Broken, Clause, Driver, suite};
use runs::Instant;

use crate::moved::MovedClock;

/// Returns the instant at which each test's clock starts, `later` seconds on.
fn at(later: u64) -> Instant {
    let start: Instant = "2026-12-24T09:00:00Z".parse().unwrap();
    start.later_by(Duration::from_secs(later))
}

/// A fault that a clock is planted with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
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
    /// Its wait ends at its second poll, whatever the wall, where its instant had not come at its first.
    SecondPoll,
    /// Its wait ends half a second before its instant.
    HalfEarly,
    /// Its wait sleeps once, the lesser of the time left and one second, and never reads the wall again.
    Capped,
    /// Its wait reads the wall at each poll and keeps no waker, so no move wakes the task that awaits it.
    NoWake,
    /// Its wait of an instant that was past when it was asked for never ends.
    PastHangs,
    /// None: it is right, on a host that stalls, so that the wall stands 1.1 seconds later after each read of `now`.
    Stalled,
}

/// A clock that the test moves, planted with a fault where one is given, and the driver that gives it to the suite.
struct Planted {
    /// The wall, where the test moved it.
    wall: MovedClock,
    /// The count by which an [`Fault::OwnCount`] clock's wait ends.
    count: MovedClock,
    /// The fault, none for a clock that the test moves as it is.
    fault: Option<Fault>,
}

impl Planted {
    /// Returns a clock that the test moves, at [`at`]`(0)`, with `fault` where one is given.
    fn new(fault: Option<Fault>) -> Self {
        Self {
            wall: MovedClock::new(at(0)),
            count: MovedClock::new(at(0)),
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
                | Fault::SecondPoll
                | Fault::HalfEarly
                | Fault::Capped
                | Fault::NoWake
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
        let capped = self
            .wall
            .until(at.min(asked.later_by(Duration::from_secs(1))));
        let moved = &self.wall;
        async move {
            match fault {
                Some(Fault::Early) => {}
                Some(Fault::Never) if asked < at => pending().await,
                Some(Fault::PastHangs) if at < asked => pending().await,
                Some(Fault::OwnCount) => count.await,
                Some(Fault::Late) => late.await,
                Some(Fault::Capped) => capped.await,
                Some(Fault::SecondPoll) => second_poll(moved, at).await,
                Some(Fault::HalfEarly) => half_early(moved, at).await,
                Some(Fault::NoWake) => {
                    poll_fn(|_| {
                        if moved.now() >= at {
                            Poll::Ready(())
                        } else {
                            Poll::Pending
                        }
                    })
                    .await;
                }
                Some(Fault::Never | Fault::Ahead | Fault::PastHangs | Fault::Stalled) | None => {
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
        if self.fault == Some(Fault::OwnCount) {
            self.count.move_to(at);
        } else {
            self.wall.move_to(at);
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

/// Returns a wait on `wall` that ends half a second before `at`, waking its task at each poll before then.
fn half_early(wall: &MovedClock, at: Instant) -> impl Future<Output = ()> {
    poll_fn(move |context| {
        if wall.now().later_by(Duration::from_millis(500)) >= at {
            Poll::Ready(())
        } else {
            context.waker().wake_by_ref();
            Poll::Pending
        }
    })
}

/// Returns what the suite answers for a clock planted with `fault`, where it ends when it is first asked.
fn suite_of(fault: Fault) -> Option<Result<(), Broken>> {
    at_once(suite(&Planted::new(Some(fault))))
}

/// The answer of a suite that a clock breaks at [`Clause::Until`].
const UNTIL: Option<Result<(), Broken>> = Some(Err(Broken {
    clause: Clause::Until,
}));

/// A waker that counts how often it is woken.
#[derive(Default)]
struct Counted(AtomicUsize);

impl Wake for Counted {
    fn wake(self: Arc<Self>) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

/// A wait on a clock, polled by the test with a waker of its own that counts its wakes.
struct Polled<F> {
    /// The wait.
    future: Pin<Box<F>>,
    /// Its wakes.
    woken: Arc<Counted>,
}

impl<F: Future<Output = ()>> Polled<F> {
    /// Returns `future`, not yet polled.
    fn new(future: F) -> Self {
        Self {
            future: Box::pin(future),
            woken: Arc::default(),
        }
    }

    /// Polls the wait once, and returns whether it ended.
    fn ended(&mut self) -> bool {
        let waker = Waker::from(Arc::clone(&self.woken));
        let poll = self.future.as_mut().poll(&mut Context::from_waker(&waker));
        poll == Poll::Ready(())
    }

    /// Returns how often the wait was woken.
    fn woken(&self) -> usize {
        self.woken.0.load(Ordering::SeqCst)
    }
}

/// A clock that the test moves passes the clock's suite.
///
/// Scenario: the suite is run over a clock that the test moves, with no fault.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn a_clock_that_the_test_moves_passes_the_suite() {
    assert_eq!(at_once(suite(&Planted::new(None))), Some(Ok(())));
}

/// A clock whose wait ends before its instant breaks the clause of `until`.
///
/// Scenario: the suite is run over a clock whose wait ends on its first poll, whatever its instant.
///
/// Expected behavior:
/// - it breaks `until`, at the first poll of the wait of an instant one second on.
#[test]
fn a_clock_whose_wait_ends_early_breaks_until() {
    assert_eq!(
        at_once(suite(&Planted::new(Some(Fault::Early)))),
        Some(Err(Broken {
            clause: Clause::Until,
        }))
    );
}

/// A clock whose wait never ends does not pass the suite.
///
/// Scenario: the suite is run over a clock whose wait of an instant that had not come never ends, even once the driver has let the clock come to it.
///
/// Expected behavior:
/// - the suite does not end, so it does not pass.
#[test]
fn a_clock_whose_wait_never_ends_does_not_pass() {
    assert_eq!(at_once(suite(&Planted::new(Some(Fault::Never)))), None);
}

/// A clock whose wait of an instant that has come does not end on its first poll breaks the clause of `until`.
///
/// Scenario: the suite is run over a clock whose wait ends a second after its instant, also where the instant had come.
///
/// Expected behavior:
/// - it breaks `until`, at the wait of the instant at which the clock stands.
#[test]
fn a_clock_whose_wait_of_an_instant_that_has_come_waits_breaks_until() {
    assert_eq!(
        at_once(suite(&Planted::new(Some(Fault::Late)))),
        Some(Err(Broken {
            clause: Clause::Until
        }))
    );
}

/// A clock that does not read the wall breaks the clause of `now`.
///
/// Scenario: the suite is run over a clock that reads one second ahead of the wall.
///
/// Expected behavior:
/// - it breaks `now`, before `until` is asked.
#[test]
fn a_clock_ahead_of_the_wall_breaks_now() {
    assert_eq!(
        at_once(suite(&Planted::new(Some(Fault::Ahead)))),
        Some(Err(Broken {
            clause: Clause::Now,
        }))
    );
}

/// A clock whose wait ends by a count of its own, which runs ahead of a wall that stands still, as after the wall was set back, breaks the clause of `until`.
///
/// Scenario: the suite is run over a clock whose wait ends when a count of its own reaches the instant, which the driver moves, while the wall stays where it stood.
///
/// Expected behavior:
/// - it breaks `until`: the wait ended with `now` before its instant.
#[test]
fn a_clock_whose_wait_ends_by_its_own_count_breaks_until() {
    assert_eq!(
        at_once(suite(&Planted::new(Some(Fault::OwnCount)))),
        Some(Err(Broken {
            clause: Clause::Until,
        }))
    );
}

/// A clock whose wait ends at its second poll breaks the clause of `until`.
///
/// Scenario: the suite is run over a clock whose wait ends at its second poll, whatever the wall, where its instant had not come at its first.
///
/// Expected behavior:
/// - it breaks `until`, at the second poll of the wait of an instant one second on, made at once after the first.
#[test]
fn a_clock_whose_wait_ends_at_its_second_poll_breaks_until() {
    assert_eq!(suite_of(Fault::SecondPoll), UNTIL);
}

/// A clock whose wait ends half a second before its instant breaks the clause of `until`.
///
/// Scenario: the suite is run over a clock whose wait ends once the wall is half a second short of its instant.
///
/// Expected behavior:
/// - it breaks `until`, at the poll of the wait of an instant one second on made once the driver has let the clock come to half of that second.
#[test]
fn a_clock_whose_wait_ends_half_a_second_early_breaks_until() {
    assert_eq!(suite_of(Fault::HalfEarly), UNTIL);
}

/// A clock whose wait sleeps once, capped at one second, breaks the clause of `until`.
///
/// Scenario: the suite is run over a clock whose wait sleeps the lesser of the time left and one second, and never reads the wall again.
///
/// Expected behavior:
/// - it breaks `until`, at the poll of the wait of an instant an hour on made once the driver has let the clock come to one second on.
#[test]
fn a_clock_whose_wait_sleeps_once_capped_breaks_until() {
    assert_eq!(suite_of(Fault::Capped), UNTIL);
}

/// A clock whose wait wakes no task does not pass the suite.
///
/// Scenario: the suite is run over a clock whose wait reads the wall at each poll and keeps no waker.
///
/// Expected behavior:
/// - the suite does not end, since it awaits the wake of the wait of an instant one second on, once the driver has let the clock come to it, so it does not pass.
#[test]
fn a_clock_whose_wait_wakes_no_task_does_not_pass() {
    assert_eq!(suite_of(Fault::NoWake), None);
}

/// A clock whose wait of an instant that is past never ends breaks the clause of `until`.
///
/// Scenario: the suite is run over a clock whose wait of an instant before the wall, when it is asked for, never ends.
///
/// Expected behavior:
/// - it breaks `until`, at the first poll of the wait of the driver's first read of the wall, asked for once the driver has let the clock come half a second on.
#[test]
fn a_clock_whose_wait_of_a_past_instant_never_ends_breaks_until() {
    assert_eq!(suite_of(Fault::PastHangs), UNTIL);
}

/// A right clock on a host that stalls passes the suite: a wait may end at its first poll where the wall has passed its instant.
///
/// Scenario: the suite is run over a clock that the test moves, on which the wall stands 1.1 seconds later after each read of `now`, so that the wait of an instant one second on is past when it is first polled.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn a_right_clock_on_a_host_that_stalls_passes_the_suite() {
    assert_eq!(suite_of(Fault::Stalled), Some(Ok(())));
}

/// One move wakes every wait at or before it, each once, and leaves the others.
///
/// Scenario: waits on a clock that the test moves at one, two and three seconds on, the first polled twice before the move; the clock is moved to two seconds on, and there again before the waits are polled.
///
/// Expected behavior:
/// - the waits at one and two seconds are woken once each, the first too, though two moves reached them, and each then ends;
/// - the wait at three seconds is not woken, and does not end.
#[test]
fn a_move_wakes_each_wait_that_it_reaches_once() {
    let clock = MovedClock::new(at(0));
    let mut waits: Vec<_> = (1..=3)
        .map(|later| Polled::new(clock.until(at(later))))
        .collect();
    assert!(!waits[0].ended());
    for wait in &mut waits {
        assert!(!wait.ended());
    }
    clock.move_to(at(2));
    clock.move_to(at(2));
    let woken: Vec<usize> = waits.iter().map(Polled::woken).collect();
    assert_eq!(woken, vec![1, 1, 0]);
    let ended: Vec<bool> = waits.iter_mut().map(Polled::ended).collect();
    assert_eq!(ended, vec![true, true, false]);
}

/// A wait that was woken, and is polled after the clock went back, waits again, and the next move that reaches its instant wakes it.
///
/// Scenario: a wait at two seconds on; the clock is moved to two seconds on, then back to one, the wait is polled, then the clock is moved to one and a half and to two seconds on.
///
/// Expected behavior:
/// - the first move wakes it;
/// - polled after the clock went back, it does not end, and the move to one and a half does not wake it;
/// - the move to two seconds on wakes it again, and it then ends.
#[test]
fn a_wait_polled_after_the_clock_went_back_is_woken_by_the_next_move_that_reaches_it() {
    let clock = MovedClock::new(at(0));
    let mut wait = Polled::new(clock.until(at(2)));
    assert!(!wait.ended());
    clock.move_to(at(2));
    assert_eq!(wait.woken(), 1);
    clock.move_to(at(1));
    assert!(!wait.ended());
    clock.move_to(at(1).later_by(Duration::from_millis(500)));
    assert_eq!(wait.woken(), 1);
    clock.move_to(at(2));
    assert_eq!(wait.woken(), 2);
    assert!(wait.ended());
}

/// A move back wakes no wait.
///
/// Scenario: a wait at two seconds on, on a clock at one second on, which is moved back to its start.
///
/// Expected behavior:
/// - the wait is not woken, and does not end.
#[test]
fn a_move_back_wakes_no_wait() {
    let clock = MovedClock::new(at(1));
    let mut wait = Polled::new(clock.until(at(2)));
    assert!(!wait.ended());
    clock.move_to(at(0));
    assert_eq!(wait.woken(), 0);
    assert!(!wait.ended());
}

/// The suite's own poll needs nothing but the clock: a wait of an instant that has come ends on its first poll.
///
/// Scenario: a wait of the instant at which a clock that the test moves stands.
///
/// Expected behavior:
/// - it ends on its first poll, and is never woken.
#[test]
fn a_wait_of_an_instant_that_has_come_ends_at_once() {
    let clock = MovedClock::new(at(1));
    let mut wait = Polled::new(clock.until(at(1)));
    assert!(wait.ended());
    assert_eq!(wait.woken(), 0);
    let earlier = pin!(clock.until(at(0)));
    assert_eq!(at_once(earlier), Some(()));
}

/// A wait that is dropped is not woken by a move that reaches its instant.
///
/// Scenario: a wait at two seconds on, on a clock that the test moves, polled once and dropped; the clock is then moved to two seconds on.
///
/// Expected behavior:
/// - the wait's waker is never woken.
#[test]
fn a_dropped_wait_is_not_woken_by_a_move_that_reaches_it() {
    let clock = MovedClock::new(at(0));
    let mut wait = Polled::new(clock.until(at(2)));
    assert!(!wait.ended());
    let woken = Arc::clone(&wait.woken);
    drop(wait);
    clock.move_to(at(2));
    assert_eq!(woken.0.load(Ordering::SeqCst), 0);
}
