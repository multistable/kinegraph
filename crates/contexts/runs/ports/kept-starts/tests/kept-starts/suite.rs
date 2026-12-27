// SPDX-License-Identifier: Apache-2.0
//! The suite passes an adapter of both ports that keeps to them, and catches each fault of this port at its clause.

use at_once::at_once;
use kinegraph_access::Space;
use kinegraph_kept_starts::{Broken, Clause, suite};

use crate::keeping::{Fault, Keeping};

/// Returns the two spaces that the suite is run over, whose order byte by byte is not their order with each `-` left out.
#[cfg(test)]
fn spaces() -> (Space, Space) {
    ("team-b".parse().unwrap(), "teama".parse().unwrap())
}

/// An adapter that keeps to the port passes, at once.
///
/// Scenario: the suite is run over an empty adapter of both ports that keeps in memory, with no fault, handed its two spaces in each order.
///
/// Expected behavior:
/// - it passes when it is first asked, in each.
#[test]
fn an_adapter_that_keeps_to_the_port_passes() {
    let (space, other) = spaces();
    let passed = [(&space, &other), (&other, &space)]
        .map(|(space, other)| at_once(suite(&Keeping::default(), space, other)));

    assert_eq!(passed, [Some(Ok(())), Some(Ok(()))]);
}

/// An adapter with a fault breaks the clause that the fault is against, and none before it.
///
/// Scenario: the suite is run over an empty adapter for each fault, handed its two spaces in each order: it reads no start back; reads a start back by its run's id in whichever space keeps it; lists as pending every start whose run has not ended; lists the starts of pending runs by their runs' ids; lists them by their instants' texts; judges whether a start's run is pending by the least record's number of a start of its run's id, in whichever space; lists, of the starts of pending runs, those of the first start's space alone; reads a start back after the write that ended its run; lists the starts of pending runs at one instant by their runs' ids, then their spaces; lists them by their spaces, then their instants; compares runs' ids with each `-` left out; or compares spaces' names with each `-` left out.
///
/// Expected behavior:
/// - each breaks, by its answer, the clause named beside it below, in each order of the spaces.
#[test]
fn an_adapter_with_a_fault_breaks_its_clause() {
    let (space, other) = spaces();
    let faults = [
        (Fault::NeverWritten, Clause::Written),
        (Fault::AnySpace, Clause::Absent),
        (Fault::WhileLive, Clause::Pending),
        (Fault::ByRun, Clause::Pending),
        (Fault::ByText, Clause::Pending),
        (Fault::RecordById, Clause::Pending),
        (Fault::FirstSpaceAlone, Clause::Pending),
        (Fault::AfterTheEnd, Clause::Ended),
        (Fault::RunBeforeSpace, Clause::Spaces),
        (Fault::SpaceFirst, Clause::Spaces),
        (Fault::SkipsHyphens, Clause::Spaces),
        (Fault::SpaceSkipsHyphens, Clause::Spaces),
    ];

    for (fault, clause) in faults {
        for (space, other) in [(&space, &other), (&other, &space)] {
            assert_eq!(
                at_once(suite(&Keeping::with(fault), space, other)),
                Some(Err(Broken::Unequal(clause))),
                "{fault:?} over {space:?} and {other:?}"
            );
        }
    }
}

/// An adapter that does not answer, or cannot read what it keeps, breaks the first clause so.
///
/// Scenario: the suite is run over an adapter that answers that it is unavailable at every read of this port, and over one that answers that what it keeps cannot be read at every read of this port.
///
/// Expected behavior:
/// - the first breaks `Written` as unavailable, and the second as unreadable.
#[test]
fn an_adapter_that_does_not_answer_or_cannot_read_is_caught() {
    let (space, other) = spaces();
    let broken = [Fault::Unavailable, Fault::Unreadable]
        .map(|fault| at_once(suite(&Keeping::with(fault), &space, &other)));

    assert_eq!(
        broken,
        [
            Some(Err(Broken::Unavailable(Clause::Written))),
            Some(Err(Broken::Unreadable(Clause::Written)))
        ]
    );
}

/// The suite refuses two spaces that cannot tell an order byte by byte from one with each `-` left out, before it asks the adapter anything.
///
/// Scenario: the suite is run over an empty adapter that keeps to the port, handed `shop` and `audit` in each order, whose order is one with `-` left out or not, and `teama` twice; then over that same adapter, handed the two spaces of these tests.
///
/// Expected behavior:
/// - each of the first three is refused at `Written` as what is not equal;
/// - the last passes, as over an adapter that was handed empty.
#[test]
fn two_spaces_that_cannot_tell_the_orders_apart_are_refused() {
    let shop: Space = "shop".parse().unwrap();
    let audit: Space = "audit".parse().unwrap();
    let teama: Space = "teama".parse().unwrap();
    let adapter = Keeping::default();
    let refused = [(&shop, &audit), (&audit, &shop), (&teama, &teama)]
        .map(|(space, other)| at_once(suite(&adapter, space, other)));

    assert_eq!(refused, [Some(Err(Broken::Unequal(Clause::Written))); 3]);
    let (space, other) = spaces();
    assert_eq!(at_once(suite(&adapter, &space, &other)), Some(Ok(())));
}
