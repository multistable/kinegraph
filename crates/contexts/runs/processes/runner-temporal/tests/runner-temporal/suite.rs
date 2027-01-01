// SPDX-License-Identifier: Apache-2.0
//! The runners' suite and their suite of messages, run through the Temporal runner (foundations §3, L13).

use std::time::Duration;

use kinegraph_runner::{message_suite, suite};

use crate::driver::OnTemporal;
use crate::limits::within;

/// The longest that a suite takes, each case's server started for it.
const LIMIT: Duration = Duration::from_secs(180);

/// The Temporal runner gives each of the runners' cases as the case says: its observations, and its commands in their order.
///
/// Scenario: each of the runners' cases is run on a development server of its own, over a store in memory: started by starting's `start` and carried out by the Temporal runner, its program carried by the server's own worker with time skipped, and each attempt settled as the case says by a worker of the test's own; the commands are those that the program told it issued, step by step.
///
/// Expected behavior:
/// - the suite passes, at each of its clauses.
#[test]
fn the_temporal_runner_passes_the_runners_suite() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let passed = runtime.block_on(within(LIMIT, "the suite", suite(&OnTemporal)));
    assert_eq!(passed, Ok(()));
}

/// The Temporal runner takes each message of the runners' cases as the case says: what the run becomes, what its record says of the message, and what whoever sent it is answered.
///
/// Scenario: each of the runners' cases of a run that is handed a message is run as the suite's are, each message handed through the Temporal runner at its place: while the run's program waits for its start to be read, once the program has the answer to its first step's write, while its first attempt is at work on the test's own worker, or once the run's program has told the step that ended the run.
///
/// Expected behavior:
/// - the suite of messages passes, at each of its clauses.
///
/// It breaks where the program takes no message while its run only waits.
#[test]
fn the_temporal_runner_passes_the_runners_suite_of_messages() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let passed = runtime.block_on(within(LIMIT, "the suite", message_suite(&OnTemporal)));
    assert_eq!(passed, Ok(()));
}
