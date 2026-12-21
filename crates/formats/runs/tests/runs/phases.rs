// SPDX-License-Identifier: Apache-2.0
//! A firing's phases against foundations §2.3: seven, in the page's order, five of them settled, each written as the page writes it.

use kinegraph_runs::Phase;
use serde_json::json;

use crate::literals::read;

/// The five settled phases.
const SETTLED: [Phase; 5] = [
    Phase::Succeeded,
    Phase::Failed,
    Phase::Skipped,
    Phase::UpstreamFailed,
    Phase::Cancelled,
];

/// Returns the phase after `phase` in the order of foundations §2.3, and none after the last. The match names every phase, so a new phase is not built until it has an arm here. That the walk reaches it is a reader's to see: a phase given `None` beside the last could be left out of the walk, and of `Phase::ALL`, with every test green.
fn after(phase: Phase) -> Option<Phase> {
    match phase {
        Phase::Pending => Some(Phase::Running),
        Phase::Running => Some(Phase::Succeeded),
        Phase::Succeeded => Some(Phase::Failed),
        Phase::Failed => Some(Phase::Skipped),
        Phase::Skipped => Some(Phase::UpstreamFailed),
        Phase::UpstreamFailed => Some(Phase::Cancelled),
        Phase::Cancelled => None,
    }
}

/// `Phase::ALL` holds every phase once, in the order of foundations §2.3.
///
/// Scenario: the phases are walked from `pending`, each to the one after it, by a match that names every phase.
///
/// Expected behavior:
/// - the walk is `Phase::ALL`, phase by phase.
#[test]
fn all_holds_every_phase_in_the_order_of_the_page() {
    let walked: Vec<Phase> =
        std::iter::successors(Some(Phase::Pending), |&phase| after(phase)).collect();
    assert_eq!(walked, Phase::ALL);
}

/// Five phases are settled, and pending and running are not.
///
/// Scenario: each of the seven phases is asked whether it is settled.
///
/// Expected behavior:
/// - `succeeded`, `failed`, `skipped`, `upstream_failed` and `cancelled` are; `pending` and `running` are not.
#[test]
fn five_phases_are_settled() {
    let settled: Vec<Phase> = Phase::ALL
        .into_iter()
        .filter(|phase| phase.is_settled())
        .collect();
    assert_eq!(settled, SETTLED);
}

/// Each phase is written as the page writes it, and read back from that.
///
/// Scenario: each of the seven phases is written, and the text is read; then texts that name no phase are read.
///
/// Expected behavior:
/// - each is written as foundations §2.3 writes it, in the page's order, and read back as itself;
/// - a phase in another case, one with a space, one that a firing has never had and one that is not text are refused.
#[test]
fn each_phase_is_written_as_the_page_writes_it_and_read_back() {
    let written: Vec<_> = Phase::ALL.into_iter().map(|phase| json!(phase)).collect();
    assert_eq!(
        written,
        [
            "pending",
            "running",
            "succeeded",
            "failed",
            "skipped",
            "upstream_failed",
            "cancelled"
        ]
    );
    let read_back: Vec<Option<Phase>> = written.iter().map(read).collect();
    assert_eq!(read_back, Phase::ALL.map(Some));
    for refused in [
        json!("Succeeded"),
        json!("upstream failed"),
        json!("terminated"),
        json!(2),
    ] {
        assert_eq!(read::<Phase>(&refused), None, "{refused}");
    }
}
