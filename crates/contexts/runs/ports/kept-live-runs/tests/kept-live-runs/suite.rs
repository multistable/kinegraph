// SPDX-License-Identifier: Apache-2.0
//! The suite passes an adapter that keeps to the port, and catches each fault at its clause.

use access::Space;
use at_once::at_once;
use kinegraph_kept_live_runs::{Broken, Clause, suite};

use crate::keeping::{Fault, Keeping};

/// Returns the two spaces that the suite is run over.
#[cfg(test)]
fn spaces() -> (Space, Space) {
    ("shop".parse().unwrap(), "audit".parse().unwrap())
}

/// An adapter that keeps to the port passes, at once, and passes the suite of `KeptRuns` too.
///
/// Scenario: this port's suite, and `KeptRuns`' suite, are each run over an empty adapter that keeps in memory, with no fault.
///
/// Expected behavior:
/// - each passes when it is first asked.
#[test]
fn an_adapter_that_keeps_to_the_port_passes_both_suites() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(suite(&Keeping::default(), &space, &other)),
        Some(Ok(()))
    );
    assert_eq!(
        at_once(kept_runs::suite(&Keeping::default(), &space, &other)),
        Some(Ok(()))
    );
}

/// An adapter with a fault breaks the clause that the fault is against, and none before it.
///
/// Scenario: the suite is run over an empty adapter for each fault: it answers a live run never started; leaves the start's `started` out; drops a step's attempts; takes any occurrence recorded; numbers occurrences by their kinds, or with one counter for a space; refuses a write from below its record alone; keeps a moved step's taking and writes; answers a moved step as made; records a second settlement; records a worker's settlement with no hand-out; keeps a timer that fired; ignores a hand-out's record; hands out an attempt that ended; keeps the record of a hand-out refused as not ready; drops attempts' keys at a run's end; leaves an ended run unmarked; or reads occurrences by a run's id alone.
///
/// Expected behavior:
/// - each breaks, by its answer, the clause named beside it below.
#[test]
fn an_adapter_with_a_fault_breaks_its_clause() {
    let (space, other) = spaces();
    let faults = [
        (Fault::MadeUp, Clause::Empty),
        (Fault::NoStart, Clause::Start),
        (Fault::AttemptDropped, Clause::Step),
        (Fault::ByKind, Clause::Numbers),
        (Fault::OneCounter, Clause::Numbers),
        (Fault::TimerKept, Clause::FiredOnce),
        (Fault::AnyNumber, Clause::NotNext),
        (Fault::BelowOnly, Clause::Moved),
        (Fault::MovedButKept, Clause::Moved),
        (Fault::AsMade, Clause::Moved),
        (Fault::SettledTwice, Clause::SettledOnce),
        (Fault::AnySettlement, Clause::NeverHandedOut),
        (Fault::EndedBeforeUnknown, Clause::NeverHandedOut),
        (Fault::ByKey, Clause::Ready),
        (Fault::NoNext, Clause::Ready),
        (Fault::Early, Clause::Ready),
        (Fault::AnyCount, Clause::Ready),
        (Fault::AnyKind, Clause::Ready),
        (Fault::FromIgnored, Clause::HandOut),
        (Fault::MarkIgnored, Clause::HandOut),
        (Fault::HandOutButKept, Clause::HandOut),
        (Fault::HandedOutReady, Clause::HandOut),
        (Fault::KeyDropped, Clause::Ended),
        (Fault::EndUnmarked, Clause::Ended),
        (Fault::UnknownAfterTheEnd, Clause::Ended),
        (Fault::EndedFirst, Clause::Ended),
        (Fault::OneSpace, Clause::Spaces),
        (Fault::AnySpace, Clause::Spaces),
    ];

    for (fault, clause) in faults {
        assert_eq!(
            at_once(suite(&Keeping::with(fault), &space, &other)),
            Some(Err(Broken::Unequal(clause))),
            "{fault:?}"
        );
    }
}

/// An adapter that does not answer, or cannot read what it keeps, is caught at the first clause, at a read or at a write.
///
/// Scenario: the suite is run over an adapter that answers that it is unavailable at every call of this port; one that answers that what it keeps cannot be read at every call; and one that reads as it should and answers that it is unavailable at every write.
///
/// Expected behavior:
/// - each breaks `Empty`: the first and the last as unavailable, the second as unreadable.
#[test]
fn an_adapter_that_does_not_answer_or_cannot_read_is_caught() {
    let (space, other) = spaces();

    assert_eq!(
        [
            Fault::Unavailable,
            Fault::Unreadable,
            Fault::WritesUnavailable
        ]
        .map(|fault| at_once(suite(&Keeping::with(fault), &space, &other))),
        [
            Some(Err(Broken::Unavailable(Clause::Empty))),
            Some(Err(Broken::Unreadable(Clause::Empty))),
            Some(Err(Broken::Unavailable(Clause::Empty))),
        ]
    );
}
