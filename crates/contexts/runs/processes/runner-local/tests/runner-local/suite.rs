// SPDX-License-Identifier: Apache-2.0
//! The runners' suite, run through the local runner (foundations §3, L13).

use kinegraph_runner::suite;

use crate::driver::Local;
use crate::kept::Over;

/// The local runner gives each of the runners' cases as the case says: its observations, and its commands in their order.
///
/// Scenario: each of the runners' cases is run on a server of its own, over empty tables: started by starting's `start`, its jobs handed to a worker that waits a minute and settled as the case says, and the clock moved to each instant at which the runner next wakes; the commands are those of each step that the tables kept, and the finish of the step that ended the run.
///
/// Expected behavior:
/// - the suite passes, at both its clauses.
#[test]
fn the_local_runner_passes_the_runners_suite() {
    passes(&Over::Sqlite);
}

/// Holds the local runner to the runners' suite, each of its cases on a server whose store `over` gives.
pub(crate) fn passes(over: &Over<'_>) {
    assert_eq!(over.run(suite(&Local(over))), Ok(()));
}
