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
/// Scenario: the suite is run over an empty adapter for each fault: it answers a space in which nothing was kept as one with a deployment; it numbers with a gap; trims its texts; drops a byte order mark and carriage returns; reads back the live revisions in the order made live; orders names with `-` skipped; keeps over any number; answers a stale deployment with a number and keeps nothing of it; answers a stale deployment as moved and keeps its revisions; keeps a deployment over a number ahead; drops a revision when another of its workflow is made live; keeps a revision again; keeps the texts given last of a revision made live again; finds a revision for any workflow; keeps every space as one; answers a workflow's live revision by the first space in which the workflow has one; reads a deployment back from any space; numbers every space from one counter; finds a revision in one space alone of those that keep it; reads a revision's texts from any space that keeps it; lists every workflow whatever it is asked; lists with `-` skipped; lists from the start past a name that is no workflow; lists a workflow with the revision of it live in another space; lists the workflows of every space past a name; answers a workflow's live revision by the one of it kept last, by the one of it kept first, or by the first workflow whose name begins with the one asked; answers that no workflow has a live revision; leaves a retired workflow live; takes the live revision of a retired workflow away in every space; answers in two of its reads that a workflow that any space retired has none; lists the live workflows alone; drops a retired workflow's revisions; keeps evidence of no member as none; keeps no label; keeps the nodes that differ in a change of `changed` in the other order; reads whether a deployment pruned, its labels, its evidence or what differs in its changes from any space; or answers a number past the last with the last deployment.
///
/// Expected behavior:
/// - each breaks, by its answer, the clause named beside it below.
#[test]
fn an_adapter_with_a_fault_breaks_its_clause() {
    let (space, other) = spaces();
    let faults = [
        (Fault::NeverEmpty, Clause::Empty),
        (Fault::Gap, Clause::Numbered),
        (Fault::Trimmed, Clause::ReadBack),
        (Fault::Normalised, Clause::ReadBack),
        (Fault::InOrderMade, Clause::ReadBack),
        (Fault::HyphenSkipped, Clause::ReadBack),
        (Fault::OverAny, Clause::Moved),
        (Fault::Unrefused, Clause::Moved),
        (Fault::MovedButKept, Clause::Moved),
        (Fault::AheadTaken, Clause::Moved),
        (Fault::Dropped, Clause::Later),
        (Fault::Twice, Clause::Again),
        (Fault::Replaced, Clause::Again),
        (Fault::AnyWorkflow, Clause::OfItsWorkflow),
        (Fault::OneSpace, Clause::Apart),
        (Fault::LiveOfAnySpace, Clause::Apart),
        (Fault::WholeOfAnySpace, Clause::Apart),
        (Fault::OneCounter, Clause::EachSpace),
        (Fault::FoundInOneSpace, Clause::EachSpace),
        (Fault::TextsOfAnySpace, Clause::EachSpace),
        (Fault::WholeList, Clause::Workflows),
        (Fault::ListHyphenSkipped, Clause::Workflows),
        (Fault::AfterUnknown, Clause::Workflows),
        (Fault::ListedOfAnySpace, Clause::Workflows),
        (Fault::PagedOfAnySpace, Clause::Workflows),
        (Fault::LiveOfLastKept, Clause::LiveOf),
        (Fault::LiveOfFirstKept, Clause::LiveOf),
        (Fault::LiveOfBeginning, Clause::LiveOf),
        (Fault::LiveOfNone, Clause::LiveOf),
        (Fault::RetiredStaysLive, Clause::Retired),
        (Fault::RetiredInEverySpace, Clause::Retired),
        (Fault::RetiredOfAnySpace, Clause::Retired),
        (Fault::RetiredUnlisted, Clause::Retired),
        (Fault::RetiredDropped, Clause::Retired),
        (Fault::EmptyEvidenceDropped, Clause::Whole),
        (Fault::LabelsDropped, Clause::Whole),
        (Fault::DiffersReversed, Clause::Whole),
        (Fault::PruneOfAnySpace, Clause::Whole),
        (Fault::LabelsOfAnySpace, Clause::Whole),
        (Fault::EvidenceOfAnySpace, Clause::Whole),
        (Fault::DiffersOfAnySpace, Clause::Whole),
        (Fault::PastLastAnswered, Clause::Whole),
    ];

    for (fault, clause) in faults {
        assert_eq!(
            at_once(suite(&Keeping::with(fault), &space, &other)),
            Some(Err(Broken::Unequal(clause))),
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

/// An adapter that holds what it cannot read breaks the first clause as unreadable.
///
/// Scenario: the suite is run over an adapter that answers that what it keeps cannot be read at every call.
///
/// Expected behavior:
/// - it breaks `Empty` as unreadable.
#[test]
fn an_adapter_that_cannot_read_what_it_keeps_is_caught() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(suite(&Keeping::with(Fault::Unreadable), &space, &other)),
        Some(Err(Broken::Unreadable(Clause::Empty)))
    );
}

/// An adapter whose keeps alone answer that it is unavailable breaks the clause of the numbers as unavailable.
///
/// Scenario: the suite is run over an adapter that reads as it should and answers that it is unavailable at every keep.
///
/// Expected behavior:
/// - it breaks `Numbered` as unavailable.
#[test]
fn an_adapter_whose_keeps_are_unavailable_is_caught() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(suite(
            &Keeping::with(Fault::KeepUnavailable),
            &space,
            &other
        )),
        Some(Err(Broken::Unavailable(Clause::Numbered)))
    );
}

/// An adapter whose keeps alone answer that what they read cannot be read breaks the clause of the numbers as unreadable.
///
/// Scenario: the suite is run over an adapter that reads as it should and answers that what a keep reads cannot be read at every keep.
///
/// Expected behavior:
/// - it breaks `Numbered` as unreadable.
#[test]
fn an_adapter_whose_keeps_cannot_read_is_caught() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(suite(&Keeping::with(Fault::KeepUnreadable), &space, &other)),
        Some(Err(Broken::Unreadable(Clause::Numbered)))
    );
}
