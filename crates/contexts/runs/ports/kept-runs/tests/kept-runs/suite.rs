// SPDX-License-Identifier: Apache-2.0
//! The suite passes an adapter that keeps to the port, and catches each fault at its clause.

use at_once::at_once;
use kinegraph_access::Space;
use kinegraph_kept_runs::{Broken, Clause, suite};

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
/// Scenario: the suite is run over an empty adapter for each fault: it answers a run never kept as one with no part; keeps a start whose key names a run; keys a start by its key alone; keeps every space as one; keys a start with no key as one key; cuts a key to 255 characters; drops carriage returns and trims each text; gives the parts back in the order written; gives them back by kind, and within a kind in the order written; orders a kind's parts by their names; answers an update with the parts changed at its `after` too; keeps the parts of the write that arrives last; numbers the record as that write; keeps a late write's part where none is held; keeps only the parts changed at the write's number; keeps only the kinds that it knows; keeps each part by its name alone; takes a write past the end; keeps a late write's parts after the end; drops the key at the end; keeps a start of a run kept already in place of its record; keeps the key of a start of a run kept already; makes the run of a write whose run is not kept; or keys runs by their ids alone.
///
/// Expected behavior:
/// - each breaks, by its answer, the clause named beside it below.
#[test]
fn an_adapter_with_a_fault_breaks_its_clause() {
    let (space, other) = spaces();
    let faults = [
        (Fault::NeverEmpty, Clause::Empty),
        (Fault::KeptAgain, Clause::Named),
        (Fault::KeyAlone, Clause::Apart),
        (Fault::OneSpace, Clause::Apart),
        (Fault::NoKeyAsOne, Clause::NoKey),
        (Fault::ShortKey, Clause::LongKey),
        (Fault::Normalised, Clause::ReadBack),
        (Fault::InOrderWritten, Clause::ReadBack),
        (Fault::KindThenWritten, Clause::ReadBack),
        (Fault::ByName, Clause::Lost),
        (Fault::AtLeast, Clause::Update),
        (Fault::LastWins, Clause::Ordered),
        (Fault::NumberFollows, Clause::Ordered),
        (Fault::LateKept, Clause::Ordered),
        (Fault::OnlyAtNumber, Clause::Lost),
        (Fault::KnownKinds, Clause::UnknownPart),
        (Fault::NameAlone, Clause::UnknownPart),
        (Fault::PastEnd, Clause::Ended),
        (Fault::LateAfterEnd, Clause::Ended),
        (Fault::KeyDropped, Clause::Ended),
        (Fault::Replaced, Clause::Again),
        (Fault::KeyOfAgain, Clause::Again),
        (Fault::AnyRun, Clause::NoRun),
        (Fault::ById, Clause::NoRun),
    ];

    for (fault, clause) in faults {
        assert_eq!(
            at_once(suite(&Keeping::with(fault), &space, &other)),
            Some(Err(Broken::Unequal(clause))),
            "{fault:?}"
        );
    }
}

/// An adapter that does not answer, or cannot read what it keeps, breaks the first clause so.
///
/// Scenario: the suite is run over an adapter that answers that it is unavailable at every call, and over one that answers that what it keeps cannot be read at every call.
///
/// Expected behavior:
/// - the first breaks `Empty` as unavailable, and the second as unreadable.
#[test]
fn an_adapter_that_does_not_answer_or_cannot_read_is_caught() {
    let (space, other) = spaces();

    assert_eq!(
        [Fault::Unavailable, Fault::Unreadable].map(|fault| at_once(suite(
            &Keeping::with(fault),
            &space,
            &other
        ))),
        [
            Some(Err(Broken::Unavailable(Clause::Empty))),
            Some(Err(Broken::Unreadable(Clause::Empty)))
        ]
    );
}

/// An adapter whose starts and writes alone answer that it is unavailable breaks the clause of the first start as unavailable.
///
/// Scenario: the suite is run over an adapter that reads as it should and answers that it is unavailable at every start and every write.
///
/// Expected behavior:
/// - it breaks `Kept` as unavailable.
#[test]
fn an_adapter_whose_starts_are_unavailable_is_caught() {
    let (space, other) = spaces();

    assert_eq!(
        at_once(suite(
            &Keeping::with(Fault::KeepUnavailable),
            &space,
            &other
        )),
        Some(Err(Broken::Unavailable(Clause::Kept)))
    );
}
