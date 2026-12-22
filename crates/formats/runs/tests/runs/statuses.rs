// SPDX-License-Identifier: Apache-2.0
//! A run's statuses against foundations §2.3: the four that a state holds, each written as the page writes it.

use kinegraph_runs::Status;
use serde_json::json;

use crate::literals::read;

/// Each status is written as the page writes it, and read back from that.
///
/// Scenario: each of the four statuses that a state holds is written, and the text is read; then texts that name no status of a state's are read.
///
/// Expected behavior:
/// - each is written as foundations §2.3 writes it, and read back as itself;
/// - a status in another case, `pending`, which a run has before it has a state (machine §1), the two that are written from outside the machine, `terminated` and `timed_out`, and one that is not text are refused.
#[test]
fn each_status_is_written_as_the_page_writes_it_and_read_back() {
    let statuses = [
        Status::Running,
        Status::Completed,
        Status::Failed,
        Status::Cancelled,
    ];
    let written: Vec<_> = statuses.into_iter().map(|status| json!(status)).collect();
    assert_eq!(written, ["running", "completed", "failed", "cancelled"]);
    let read_back: Vec<Option<Status>> = written.iter().map(read).collect();
    assert_eq!(read_back, statuses.map(Some));
    for refused in [
        json!("Completed"),
        json!("pending"),
        json!("terminated"),
        json!("timed_out"),
        json!(1),
    ] {
        assert_eq!(read::<Status>(&refused), None, "{refused}");
    }
}
