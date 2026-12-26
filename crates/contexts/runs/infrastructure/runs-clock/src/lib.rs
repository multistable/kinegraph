// SPDX-License-Identifier: Apache-2.0
//! The server's clock (local §2, §6), read from the system's time: [`SystemClock`], the adapter of runs' port [`Clock`], which the host hands runs' use cases and the runner as one value.
//!
//! [`Clock::now`] is the system's time, to the nanosecond, as an instant ([`Instant::of`]), so the time while no server ran counts (local §6), and it may go back where the system's time is set back. [`Clock::until`] sleeps on tokio's timer, and reads the system's time again at least each [`READ_AGAIN`]: tokio's timer counts the time that the process runs, and not the time that a machine sleeps, so a wait that slept its whole span at once would end late by as long as the machine slept, and a timer or a limit would come late by that much. A wait ends once the system's time has reached its instant, never before; at most [`READ_AGAIN`] after it, where the machine slept, and otherwise as soon as tokio's timer wakes it. It needs a runtime of tokio's with its time enabled.

use std::future::Future;
use std::time::{Duration, SystemTime};

use runner::Clock;
use runs::{Instant, duration_of};

/// The longest that a wait sleeps before it reads the system's time again: a machine that slept wakes a wait at most this long after its instant came. Reading it once a minute costs nothing beside that.
pub const READ_AGAIN: Duration = Duration::from_secs(60);

/// The server's clock, read from the system's time, as the crate's head says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        system_time()
    }

    fn until(&self, at: Instant) -> impl Future<Output = ()> + Send {
        until_read(system_time, at)
    }
}

/// Returns the system's time, as an instant.
#[expect(
    clippy::disallowed_methods,
    reason = "this is the server's clock, the one value that reads the system's time, which the host hands the use cases and the runner"
)]
fn system_time() -> Instant {
    Instant::of(SystemTime::now())
}

/// Waits until `read` gives `at` or later, reading it once at the start and again after each sleep, each of the time left and at most [`READ_AGAIN`].
async fn until_read(read: impl Fn() -> Instant, at: Instant) {
    loop {
        let now = read();
        if now >= at {
            return;
        }
        // The seconds left are above 0, so they are read as a duration; a duration that rounds short sleeps once more, since the time is read again.
        let left = (at.seconds_since(now).as_f64())
            .and_then(duration_of)
            .unwrap_or(READ_AGAIN);
        tokio::time::sleep(left.min(READ_AGAIN)).await;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use runs::Instant;
    use tokio::time::{Instant as Ticks, sleep};

    use super::until_read;

    /// A wait reads the system's time again at least each 60 seconds, so that a machine that slept wakes it at most 60 seconds after its instant came, and not once its whole span has passed on tokio's timer.
    ///
    /// Scenario: on tokio's stopped clock, a wait of an instant 30 minutes on is asked of a time that runs with tokio's clock, and that jumps an hour on once 10 seconds have passed, as a machine that slept an hour would.
    ///
    /// Expected behavior:
    /// - the wait ends once 60 seconds of tokio's clock have passed, at its first reading after the jump.
    #[test]
    fn a_wait_reads_the_system_s_time_again_at_least_each_60_seconds() {
        let stopped = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap();
        let started: Instant = "2026-12-25T09:00:00Z".parse().unwrap();

        let waited = stopped.block_on(async {
            let ticks = Ticks::now();
            let slept = Arc::new(AtomicBool::new(false));
            let jumped = Arc::clone(&slept);
            tokio::spawn(async move {
                sleep(Duration::from_secs(10)).await;
                jumped.store(true, Ordering::SeqCst);
            });
            let time = || {
                let hour = if slept.load(Ordering::SeqCst) {
                    Duration::from_hours(1)
                } else {
                    Duration::ZERO
                };
                started.later_by(ticks.elapsed() + hour)
            };
            until_read(time, started.later_by(Duration::from_mins(30))).await;
            ticks.elapsed()
        });

        assert_eq!(waited, Duration::from_secs(60));
    }
}
