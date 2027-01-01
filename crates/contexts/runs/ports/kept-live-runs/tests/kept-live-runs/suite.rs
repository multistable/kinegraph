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
/// Scenario: the suite is run over an empty adapter for each fault: it answers a live run never started; leaves the start's `started` out; gives the live runs of a space, or the timers of one instant, in the order down; drops a step's attempts; numbers occurrences by their kinds, or with one counter for a space; keeps a timer that fired; takes a timer of any run of the space, whichever run a firing names; gives the timers before the instant asked for alone; takes any occurrence recorded, or one never recorded; refuses a write from below its record alone; keeps the taking and writes of a step made from another record, or its writes alone; answers such a step as made; records a second settlement; records a worker's settlement with no hand-out; answers it as ended once the attempt has ended; settles an attempt of any run of the space, whichever run a settlement names; orders ready attempts by key, gives no next instant, gives them early, past the count, of any kind, or ended with no hand-out, or gives the next ready instant among the waiting attempts of runs that ended too; ignores a hand-out's record; hands out an attempt that ended; keeps the record of a hand-out refused as of an attempt that does not wait; marks an attempt handed out from a record above its own, and then refuses it as made from another record; gives a handed-out attempt as ready; hands out from a record above its own; drops attempts' keys at a run's end; leaves an ended run unmarked; answers the engine's settlement of an attempt never had after the end as unknown; answers a worker's settlement of one never had after the end as ended, or of one kept and never handed out; reads occurrences by a run's id alone; gives the ready attempts, or the next ready instant, of every space; finds an attempt by its key in any space; records a settlement for a run of that id in any space; takes a timer of a run of that id in any space; gives, as the last occurrence taken of a live run, that of a run of its id in any space; removes what a run of that id goes on from in every space as a write ends one; removes what every other run of the space goes on from as a step ends one; gives the ready attempts, or the next ready instant, of the runs that it is asked to leave out; gives a deadline as lost, or a lost attempt as past its deadline; leaves waiting attempts out of the limits; gives the limits before the instant asked for alone; gives no next limit; orders the limits by key first, or those of one instant by space first or by key down; gives the limit of a settled attempt, or of an attempt of an ended run; gives the limits of one space alone; keeps a worker's limit for a hand-out to no worker; answers a beat as kept and moves nothing; keeps a beat of an attempt never handed out, or of one settled; answers a beat of an attempt never handed out as ended where its run has ended; keeps a beat at or past an attempt's first limit; moves every limit at a beat as a worker's 90 seconds; finds a beat's attempt by its key in any space; moves the attempt of a beat's key in every space; or answers a beat of an attempt that ended with no hand-out as ended.
///
/// Expected behavior:
/// - each breaks, by its answer, the clause named beside it below.
#[test]
fn an_adapter_with_a_fault_breaks_its_clause() {
    let faults = [
        (Fault::MadeUp, Clause::Empty),
        (Fault::NoStart, Clause::Start),
        (Fault::LiveIdsDown, Clause::Start),
        (Fault::AttemptDropped, Clause::Step),
        (Fault::TimersKeysDown, Clause::Step),
        (Fault::ByKind, Clause::Numbers),
        (Fault::OneCounter, Clause::Numbers),
        (Fault::TimerKept, Clause::FiredOnce),
        (Fault::TimersBeforeOnly, Clause::FiredOnce),
        (Fault::FiredOfAnyRun, Clause::FiredOnce),
        (Fault::AnyNumber, Clause::NotNext),
        (Fault::Unrecorded, Clause::NotNext),
        (Fault::BelowOnly, Clause::OtherRecord),
        (Fault::OtherRecordButKept, Clause::OtherRecord),
        (Fault::AsMade, Clause::OtherRecord),
        (Fault::OtherRecordWritesKept, Clause::OtherRecord),
        (Fault::SettledTwice, Clause::SettledOnce),
        (Fault::AnySettlement, Clause::NeverHandedOut),
        (Fault::EndedBeforeUnknown, Clause::NeverHandedOut),
        (Fault::SettledOfAnyRun, Clause::NeverHandedOut),
        (Fault::ByKey, Clause::Ready),
        (Fault::NoNext, Clause::Ready),
        (Fault::Early, Clause::Ready),
        (Fault::AnyCount, Clause::Ready),
        (Fault::AnyKind, Clause::Ready),
        (Fault::ReadyEnded, Clause::Ready),
        (Fault::NextOfEnded, Clause::Ready),
        (Fault::FromIgnored, Clause::HandOut),
        (Fault::MarkIgnored, Clause::HandOut),
        (Fault::HandOutButKept, Clause::HandOut),
        (Fault::OtherRecordButMarked, Clause::HandOut),
        (Fault::HandedOutReady, Clause::HandOut),
        (Fault::AboveHandedOut, Clause::HandOut),
        (Fault::KeyDropped, Clause::Ready),
        (Fault::EndUnmarked, Clause::Ended),
        (Fault::UnknownAfterTheEnd, Clause::Ended),
        (Fault::EndedFirst, Clause::Ended),
        (Fault::EndedFirstOfKept, Clause::Ended),
        (Fault::OneSpace, Clause::Spaces),
        (Fault::AnySpace, Clause::Spaces),
        (Fault::NextAnySpace, Clause::Spaces),
        (Fault::AttemptAnySpace, Clause::Spaces),
        (Fault::SettledAnySpace, Clause::Spaces),
        (Fault::FiredAnySpace, Clause::Spaces),
        (Fault::TakenAnySpace, Clause::Spaces),
        (Fault::EndInEverySpace, Clause::Spaces),
        (Fault::StepEndsItsSpace, Clause::Spaces),
        (Fault::LeftOutGiven, Clause::LeftOut),
        (Fault::NextOfLeftOut, Clause::LeftOut),
        (Fault::LostOnly, Clause::Limits),
        (Fault::DeadlineOnly, Clause::Limits),
        (Fault::NoWait, Clause::Limits),
        (Fault::BeforeOnly, Clause::Limits),
        (Fault::LimitsNoNext, Clause::Limits),
        (Fault::LimitsByKey, Clause::Limits),
        (Fault::LimitsBySpace, Clause::Limits),
        (Fault::LimitsKeysDown, Clause::Limits),
        (Fault::LimitOfSettled, Clause::Limits),
        (Fault::LimitOfEndedRun, Clause::Limits),
        (Fault::LimitsOneSpace, Clause::Limits),
        (Fault::HandOutLimitIgnored, Clause::Limits),
        (Fault::BeatIgnored, Clause::Beat),
        (Fault::BeatOfAnyAttempt, Clause::Beat),
        (Fault::BeatAfterTheEnd, Clause::Beat),
        (Fault::BeatEndedFirst, Clause::Beat),
        (Fault::BeatPastItsLimit, Clause::Beat),
        (Fault::BeatMovesEveryLimit, Clause::Beat),
        (Fault::BeatAnySpace, Clause::Beat),
        (Fault::BeatInEverySpace, Clause::Beat),
        (Fault::BeatEndedBeforeHandOut, Clause::Beat),
    ];

    for (fault, clause) in faults {
        breaks(fault, clause);
    }
}

/// An adapter that keeps wrongly what a step records for want of a runner breaks the last clause, and none before it.
///
/// Scenario: the suite is run over an empty adapter for each fault of the settlement that a step writes in place of an attempt at the work of a mounted process: it drops it; numbers it next after the occurrence that the step took, though another was recorded since; numbers the two of one step the same; records it at the instant of the occurrence that the step took; or takes it with the step.
///
/// Expected behavior:
/// - each breaks, by its answer, `NoRunner`.
#[test]
fn a_fault_of_no_runner_breaks_its_clause() {
    for fault in [
        Fault::NoRunnerDropped,
        Fault::NoRunnerAfterTaken,
        Fault::NoRunnersOneNumber,
        Fault::NoRunnerEarly,
        Fault::NoRunnerTaken,
    ] {
        breaks(fault, Clause::NoRunner);
    }
}

/// An adapter that keeps a message wrongly breaks the clause that the fault is against, and none before it.
///
/// Scenario: the suite is run over an empty adapter for each fault of a message: it answers one of a run that it does not keep as of a run that has ended; records one of a run that has ended; answers one as recorded and drops it; records the first of an id alone; records one in the place of the run's last occurrence; records one for the first run of that id in any space; or keeps a run that is sent one before any step of it as one whose first occurrence is taken.
///
/// Expected behavior:
/// - the first breaks, by its answer, `Empty`, the second `Ended`, and each of the others `Message`.
#[test]
fn a_fault_of_a_message_breaks_its_clause() {
    for (fault, clause) in [
        (Fault::MessageEndedOfNone, Clause::Empty),
        (Fault::MessageAfterTheEnd, Clause::Ended),
        (Fault::MessageDropped, Clause::Message),
        (Fault::MessageOnce, Clause::Message),
        (Fault::MessageOverLast, Clause::Message),
        (Fault::MessageAnySpace, Clause::Message),
        (Fault::MessageTakesTheStart, Clause::Message),
    ] {
        breaks(fault, clause);
    }
}

/// Asserts that an empty adapter that keeps with `fault` breaks `clause` by its answer, and no clause before it.
#[cfg(test)]
fn breaks(fault: Fault, clause: Clause) {
    let (space, other) = spaces();
    assert_eq!(
        at_once(suite(&Keeping::with(fault), &space, &other)),
        Some(Err(Broken::Unequal(clause))),
        "{fault:?}"
    );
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
