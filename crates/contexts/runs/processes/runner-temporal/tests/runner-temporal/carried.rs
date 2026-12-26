// SPDX-License-Identifier: Apache-2.0
//! The program on Temporal's development server: a run carried to its end through the runner, the server's worker and its two activities, over the ports' adapters in memory, gives what the runners' suite expects of its case.

use std::time::Duration;

use kinegraph_runs::record::Status;

use crate::temporal::{carried, case, expected, graphs};

/// The longest that a test of the program runs, its server's start counted.
const LIMIT: Duration = Duration::from_secs(60);

/// The wait of the thin workflow's small order.
const THIRTY_DAYS: Duration = Duration::from_hours(30 * 24);

/// A run of the thin workflow's small order waits 30 days on a timer of Temporal's, and ends once it fires, with time skipped.
///
/// Scenario: the case `thin_small` is started in `shop` through runs' start and the Temporal runner, its program is carried by the server's worker, and the server is asked to skip time for it.
///
/// Expected behavior:
/// - the program ends within the test's limit;
/// - the record that the store keeps gives what the runners' suite expects of the case;
/// - the run ended at least 30 days after it started.
///
/// It breaks where the program's timer is not set to the wait's instant, and where time is not skipped.
#[test]
fn a_run_that_waits_thirty_days_ends_once_its_timer_fires_with_time_skipped() {
    carried(LIMIT, |rig| async move {
        let case = case("thin_small");
        rig.deploy(&case);
        let graphs = graphs();
        rig.serving(
            &graphs,
            Box::pin(async {
                let run = rig.start(&case, &graphs).await;
                rig.skip_time(&run).await;
                rig.ended(&run).await;
                assert_eq!(rig.observed(&run).await, expected(&case));
                let record = rig.record(&run).await;
                let Status::Completed { ended_at, .. } = record.run.status else {
                    panic!("the run did not complete: {:?}", record.run.status);
                };
                assert!(ended_at >= record.run.started_at.later_by(THIRTY_DAYS));
            }),
        )
        .await;
    });
}
