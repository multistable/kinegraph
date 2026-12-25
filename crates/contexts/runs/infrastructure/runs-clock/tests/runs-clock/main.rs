// SPDX-License-Identifier: Apache-2.0
//! The server's clock, held to the clock's suite over the system's time, as a driver that reads the system's time beside it judges it.

use std::time::{Duration, SystemTime};

use kinegraph_runs_clock::SystemClock;
use runner::clock::{Driver, suite};
use runs::Instant;
use tokio::time::sleep;

/// The system's time, read beside the clock that the suite judges, and let pass on its own.
struct Wall;

impl Driver for Wall {
    type Clock = SystemClock;

    fn clock(&self) -> &SystemClock {
        &SystemClock
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "the test reads the system's time beside the clock that it judges, which reads it too"
    )]
    fn wall(&self) -> Instant {
        Instant::of(SystemTime::now())
    }

    async fn come_to(&self, at: Instant) {
        while self.wall() < at {
            sleep(Duration::from_millis(1)).await;
        }
    }
}

/// The server's clock passes the clock's suite over the system's time: its `now` is the system's time, and a wait ends once the system's time has reached its instant, and not before.
///
/// The suite waits for an instant one second on, so the test takes about a second of the system's time.
///
/// Scenario: the suite is run over the server's clock on tokio's runtime of one thread, with the system's time read beside it, and let pass on its own.
///
/// Expected behavior:
/// - the suite passes.
#[test]
fn the_server_s_clock_passes_the_clock_s_suite() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();

    assert_eq!(runtime.block_on(suite(&Wall)), Ok(()));
}
