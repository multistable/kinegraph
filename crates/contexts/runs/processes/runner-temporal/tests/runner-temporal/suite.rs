// SPDX-License-Identifier: Apache-2.0
//! The runners' suite, run through the Temporal runner (foundations §3, L13).

use std::time::Duration;

use kinegraph_runner::suite;

use crate::driver::OnTemporal;
use crate::limits::within;

/// The longest that the suite takes, each case's server started for it.
const LIMIT: Duration = Duration::from_secs(180);

/// The Temporal runner gives each of the runners' cases as the case says: its observations, and its commands in their order.
///
/// Scenario: each of the runners' cases is run on a development server of its own, over a store in memory: started by starting's `start` and carried out by the Temporal runner, its program carried by the server's own worker with time skipped, and each attempt settled as the case says by a worker of the test's own; the commands are those that the program told it issued, step by step.
///
/// Expected behavior:
/// - the suite passes, at both its clauses.
#[test]
fn the_temporal_runner_passes_the_runners_suite() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let passed = runtime.block_on(within(LIMIT, "the suite", suite(&OnTemporal)));
    assert_eq!(passed, Ok(()));
}
