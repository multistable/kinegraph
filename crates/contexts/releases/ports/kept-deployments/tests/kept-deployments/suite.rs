// SPDX-License-Identifier: Apache-2.0
//! The suite passes an adapter that keeps to the port, and catches each fault at its clause.

use at_once::at_once;
use kinegraph_access::Space;
use kinegraph_kept_deployments::{Broken, Clause, suite};

use crate::keeping::{Fault, Keeping};

/// Returns the two spaces that the suite is run over.
#[cfg(test)]
fn spaces() -> (Space, Space) {
    ("shop".parse().unwrap(), "audit".parse().unwrap())
}

/// An adapter that keeps to the port passes, at once.
///
/// Scenario: the suite is run over an empty adapter that keeps in memory, with no fault.
///
/// Expected behavior:
/// - it passes when it is first asked.
#[test]
fn an_adapter_that_keeps_to_the_port_passes() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(suite(&Keeping::default(), &space, &other)),
        Some(Ok(()))
    );
}

/// An adapter with a fault breaks the clause that the fault is against, and none before it.
///
/// Scenario: the suite is run over an empty adapter for each fault: one that numbers with a gap, trims its texts, reads back the live revisions in the order made live, keeps over any number, answers a stale deployment with a number and keeps nothing of it, drops a revision when another of its workflow is made live, keeps a revision again, finds a revision for any workflow, keeps every space as one, or lists every workflow whatever it is asked.
///
/// Expected behavior:
/// - each breaks its clause by its answer: `Numbered`, `ReadBack`, `ReadBack`, `Moved`, `Moved`, `Later`, `Again`, `OfItsWorkflow`, `Apart` and `Workflows`.
#[test]
fn an_adapter_with_a_fault_breaks_its_clause() {
    let (space, other) = spaces();
    let faults = [
        (Fault::Gap, Clause::Numbered),
        (Fault::Trimmed, Clause::ReadBack),
        (Fault::InOrderMade, Clause::ReadBack),
        (Fault::OverAny, Clause::Moved),
        (Fault::Unrefused, Clause::Moved),
        (Fault::Dropped, Clause::Later),
        (Fault::Twice, Clause::Again),
        (Fault::AnyWorkflow, Clause::OfItsWorkflow),
        (Fault::OneSpace, Clause::Apart),
        (Fault::WholeList, Clause::Workflows),
    ];

    for (fault, clause) in faults {
        assert_eq!(
            at_once(suite(&Keeping::with(fault), &space, &other)),
            Some(Err(Broken::Answered(clause))),
            "{fault:?}"
        );
    }
}

/// An adapter that does not answer breaks the first clause as unavailable.
///
/// Scenario: the suite is run over an adapter that answers that it is unavailable at every call.
///
/// Expected behavior:
/// - it breaks `Empty` as unavailable.
#[test]
fn an_adapter_that_does_not_answer_is_caught() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(suite(&Keeping::with(Fault::Unavailable), &space, &other)),
        Some(Err(Broken::Unavailable(Clause::Empty)))
    );
}
