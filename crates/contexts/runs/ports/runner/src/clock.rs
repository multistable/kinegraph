// SPDX-License-Identifier: Apache-2.0
//! [`Clock`], through which runs reads the server's clock (local §2, §6) for the instant of a start, and under the local runner of each occurrence, and waits on it for an instant to come, and the suite that each clock's tests run, [`suite`], by a [`Driver`] of their own, held to two clauses. The suite calls *the wall* what the server's clock shows as its driver reads it from outside the clock that it judges.
//!
//! [`Clause::Now`] bites for a clock that reads the wall alone: for a clock that a test moves, the wall is where the test moved it, so the clause holds of it by its making. [`Clause::Until`] bites for both.

use std::future::{Future, poll_fn};
use std::pin::{Pin, pin};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Wake, Waker};
use std::time::Duration;

use runs::Instant;

/// That through which runs reads the server's clock for the instant of a start, and under the local runner of each occurrence (local §2), and waits on it for an instant to come (local §2, §6): one value, which the host gives; a test gives a clock that it moves.
pub trait Clock {
    /// Returns the instant that the server's clock shows now, an instant as types §2.6 writes one. It is a date and a time of day, and no count from the program's start, so the time while no server ran counts (local §6); it may go back, as a server's clock may.
    fn now(&self) -> Instant;

    /// Returns a future that ends once [`Clock::now`] has reached `at`, never before it: on its first poll where `at` has come, and otherwise at an instant at or after `at`, as late as the implementer says. Its caller reads `now` again once it ends, since the clock may go back.
    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send;
}

/// A clause of the suite, in the order in which [`suite`] holds a clock to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`Clock::now`], read between two reads of the wall that the driver gives, is at or after the first and at or before the second.
    Now,
    /// [`Clock::until`] never ends before its instant, and ends once the clock has come to it, waking its task: a wait has not ended at any poll that the suite makes of it after which the driver's wall stands before its instant; a wait of an instant that has come, or that is past, ends on its first poll; and a wait of an instant one second on, once the driver has let the clock come to that instant, wakes its task and then ends.
    Until,
}

/// Why [`suite`] does not pass: the first clause that the clock breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Broken {
    /// The clause.
    pub clause: Clause,
}

/// What gives a clock to the suite, in the clock's own tests: the clock, the wall as the test reads it from outside the clock, and a way to let the clock come to an instant.
pub trait Driver {
    /// The clock that the suite is run over.
    type Clock: Clock;

    /// Returns the clock.
    fn clock(&self) -> &Self::Clock;

    /// Returns the wall's instant now, read from outside the clock: for a clock that the test moves, where the test moved it.
    fn wall(&self) -> Instant;

    /// Lets the clock come to `at`: a clock that the test moves is moved there, and a test of a clock that reads the wall waits until the wall has reached it.
    fn come_to(&self, at: Instant) -> impl Future<Output = ()>;
}

/// How far ahead of [`Clock::now`] the instant stands that [`Clause::Until`] waits for and lets the clock come to: long enough that a poll made just after reading `now` comes before it on a host under load, and short enough for a test of a clock that reads the wall.
const AHEAD: Duration = Duration::from_secs(1);

/// How far ahead of [`Clock::now`] the instant stands of the wait that [`Clause::Until`] requires not to end while the clock comes to the instant [`AHEAD`]: far enough that no host comes to it within the suite.
const FAR: Duration = Duration::from_hours(1);

/// Holds the driver's clock to [`Clause::Now`] and then to [`Clause::Until`], and returns the first clause that it breaks. Each poll that the suite makes of the two waits that it holds open is made with a waker of its own, which records that it was woken; the wall that the suite judges a poll by is the driver's, read after the poll. A wait need not be pending at a poll, since a right clock on a host that stalls may end it with the wall past its instant.
///
/// The suite asks first for a wait of the clock's own `now`, which ends on its first poll; then asks for a wait of an instant one second on and polls it once, and asks then for a wait of an instant an hour on and polls it; polls the wait of one second on once more once the driver has let the clock come to half of that second, and asks then for a wait of the driver's first read of the wall, which is past; polls the wait of one second on again once the driver has let the clock come to the last instant before that wait's own, and then the wait of an hour on, so that the last poll before the clock comes to the instant of the wait of one second on is of the other wait; and polls the wait of an hour on again once the driver has let the clock come there. It then awaits the wake of the wait of one second on, where it has not ended, and polls it. The wait of one second on is polled at once and at the half second, though over a clock that the test moves its poll at the last instant before that wait's own refuses whatever those two would: under a wall that passes on its own, that poll comes with the wall at or past the instant, so it lets any end pass, and those two are what refuse an early end there. It does not refuse a wait that sleeps once for longer than its second and reads the wall no more.
///
/// # Errors
///
/// [`Broken`] with the first clause that the clock breaks.
pub async fn suite(driver: &impl Driver) -> Result<(), Broken> {
    let clock = driver.clock();
    let first = driver.wall();
    let now = clock.now();
    let after = driver.wall();
    if !(first <= now && now <= after) {
        return Err(Broken {
            clause: Clause::Now,
        });
    }
    if until_held(driver, first).await {
        Ok(())
    } else {
        Err(Broken {
            clause: Clause::Until,
        })
    }
}

/// Returns whether the driver's clock keeps to [`Clause::Until`], where the driver's first read of the wall was `first`.
async fn until_held(driver: &impl Driver, first: Instant) -> bool {
    let clock = driver.clock();
    let now = clock.now();
    if !ends_on_its_first_poll(clock.until(now)) {
        return false;
    }
    let (later, far) = (now.later_by(AHEAD), now.later_by(FAR));
    let mut soon = Wait::new(clock.until(later), later);
    if !soon.polled(driver) {
        return false;
    }
    let mut long = Wait::new(clock.until(far), far);
    if !long.polled(driver) {
        return false;
    }
    driver.come_to(now.later_by(AHEAD / 2)).await;
    if !soon.polled(driver) {
        return false;
    }
    if !ends_on_its_first_poll(clock.until(first)) {
        return false;
    }
    driver
        .come_to(now.later_by(AHEAD.saturating_sub(Duration::from_nanos(1))))
        .await;
    if !(soon.polled(driver) && long.polled(driver)) {
        return false;
    }
    driver.come_to(later).await;
    if !long.polled(driver) {
        return false;
    }
    if soon.ended {
        return true;
    }
    soon.woken.woken().await;
    soon.polled(driver) && soon.ended
}

/// A wait that the suite polls, with the waker of its polls.
struct Wait<F> {
    /// The wait.
    future: Pin<Box<F>>,
    /// Its instant.
    at: Instant,
    /// Whether it has ended.
    ended: bool,
    /// The waker of its polls.
    woken: Arc<Woken>,
}

impl<F: Future<Output = ()>> Wait<F> {
    /// Returns `future`, the wait of `at`, not yet polled.
    fn new(future: F, at: Instant) -> Self {
        Self {
            future: Box::pin(future),
            at,
            ended: false,
            woken: Arc::default(),
        }
    }

    /// Polls the wait, where it has not ended, with a waker that records a wake from this poll on; and returns whether it keeps to [`Clause::Until`] there: it has not ended, or the driver's wall, read after the poll, is at or after its instant.
    fn polled(&mut self, driver: &impl Driver) -> bool {
        if self.ended {
            return true;
        }
        self.woken.woken.store(false, Ordering::SeqCst);
        let waker = Waker::from(Arc::clone(&self.woken));
        let poll = self.future.as_mut().poll(&mut Context::from_waker(&waker));
        self.ended = poll.is_ready();
        !self.ended || driver.wall() >= self.at
    }
}

/// The waker of a wait's polls: whether it was woken since the last poll, and the suite's task, which a wake wakes where the suite awaits it.
#[derive(Default)]
struct Woken {
    /// Whether it was woken since the last poll.
    woken: AtomicBool,
    /// The suite's task, where it awaits a wake.
    task: Mutex<Option<Waker>>,
}

impl Woken {
    /// Returns a future that ends once the wait was woken since its last poll.
    fn woken(&self) -> impl Future<Output = ()> + '_ {
        poll_fn(|context| {
            let mut task = self.task.lock().unwrap_or_else(PoisonError::into_inner);
            if self.woken.load(Ordering::SeqCst) {
                Poll::Ready(())
            } else {
                *task = Some(context.waker().clone());
                Poll::Pending
            }
        })
    }
}

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.woken.store(true, Ordering::SeqCst);
        let task = (self.task.lock().unwrap_or_else(PoisonError::into_inner)).take();
        if let Some(task) = task {
            task.wake();
        }
    }
}

/// Returns whether `future` ends on its first poll, made with a waker that does nothing.
fn ends_on_its_first_poll(future: impl Future<Output = ()>) -> bool {
    let future = pin!(future);
    future
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready()
}
