// SPDX-License-Identifier: Apache-2.0
//! The wall's clock (local §2, §6): [`Clock`], which runs reads for the instant of a start and of each occurrence and waits on for an instant to come, and the suite that each clock's tests run, [`suite`], by a [`Driver`] of their own, held to two clauses.
//!
//! [`Clause::Now`] bites for a clock that reads the wall alone: for a clock that a test moves, the wall is where the test moved it, so the clause holds of it by its making. [`Clause::Until`] bites for both. The host's clock passes the suite in its own tests, with the change that serves runs.

use std::future::Future;
use std::pin::pin;
use std::task::{Context, Waker};
use std::time::Duration;

use runs::Instant;

/// The wall's clock, which runs reads for the instant of a start and of each occurrence (local §2), and waits on for an instant to come (local §2, §6): one value, which the host gives and which runs' `start` and the runner share; a test gives a clock that it moves.
pub trait Clock {
    /// Returns the wall's instant now, an instant as types §2.6 writes one. It is the wall's, and no count from the program's start, so the time while no server ran counts (local §6); it may go back, as the wall may.
    fn now(&self) -> Instant;

    /// Returns a future that ends once [`Clock::now`] has reached `at`, never before it: on its first poll where `at` has come, and otherwise at an instant at or after `at`, as late as the implementer says. Its caller reads `now` again once it ends, since the wall may go back.
    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send;
}

/// A clause of the suite, in the order in which [`suite`] holds a clock to them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clause {
    /// [`Clock::now`], read between two reads of the wall that the driver gives, is at or after the first and at or before the second.
    Now,
    /// [`Clock::until`] of an instant that has come ends on its first poll; of an instant one second on, it has not ended on a poll made before the driver passes that instant, and once the driver has passed it, it ends, with [`Clock::now`] then at or after it.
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
    fn pass(&self, at: Instant) -> impl Future<Output = ()>;
}

/// How far ahead of [`Clock::now`] the instant stands that [`Clause::Until`] waits for: long enough that the poll made just after reading `now` comes before it on a host under load, and short enough for a test of a clock that reads the wall.
const AHEAD: Duration = Duration::from_secs(1);

/// Holds the driver's clock to [`Clause::Now`] and then to [`Clause::Until`], and returns the first clause that it breaks. A poll that the suite makes of its own, before it awaits, is made with a waker that does nothing.
///
/// # Errors
///
/// [`Broken`] with the first clause that the clock breaks.
pub async fn suite(driver: &impl Driver) -> Result<(), Broken> {
    let clock = driver.clock();
    let before = driver.wall();
    let now = clock.now();
    let after = driver.wall();
    if !(before <= now && now <= after) {
        return Err(Broken {
            clause: Clause::Now,
        });
    }
    let until = Broken {
        clause: Clause::Until,
    };
    let now = clock.now();
    if !ends_on_its_first_poll(clock.until(now)) {
        return Err(until);
    }
    let later = now.later_by(AHEAD);
    let mut waiting = pin!(clock.until(later));
    let first = waiting
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()));
    if first.is_ready() {
        return Err(until);
    }
    driver.pass(later).await;
    waiting.await;
    if clock.now() < later {
        return Err(until);
    }
    Ok(())
}

/// Returns whether `future` ends on its first poll, made with a waker that does nothing.
fn ends_on_its_first_poll(future: impl Future<Output = ()>) -> bool {
    let future = pin!(future);
    future
        .poll(&mut Context::from_waker(Waker::noop()))
        .is_ready()
}
