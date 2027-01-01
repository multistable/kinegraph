// SPDX-License-Identifier: Apache-2.0
//! The faults that the adapter can be told to keep with.

/// A fault that the adapter keeps with, each against one clause of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// It answers that it is unavailable, at every call of this port.
    Unavailable,
    /// It answers that what it keeps cannot be read, at every call of this port.
    Unreadable,
    /// It answers that it is unavailable at every write of this port, and reads as it should.
    WritesUnavailable,
    /// It answers a live run that was never started.
    MadeUp,
    /// It leaves the start's `started` out of a run's occurrences.
    NoStart,
    /// It keeps a step's record and drops the attempts that it writes.
    AttemptDropped,
    /// It takes any occurrence that is recorded, whatever was taken before it.
    AnyNumber,
    /// It refuses a write made from a record below the one that it holds, and takes one made from above it.
    BelowOnly,
    /// It keeps the taking and the writes of a step made from another record, and then refuses it.
    OtherRecordButKept,
    /// It answers a step made from a record below the one that it holds as made, and keeps nothing of it, as `KeptRuns::write` answers a late write.
    AsMade,
    /// It numbers a run's settlements and its timers' firings each apart.
    ByKind,
    /// It numbers the occurrences of every run of a space with one counter.
    OneCounter,
    /// It records a settlement of an attempt that has ended.
    SettledTwice,
    /// It records a worker's settlement of an attempt that was never handed out.
    AnySettlement,
    /// It keeps a timer that fired.
    TimerKept,
    /// It gives the timers before the instant asked for, and not one at it.
    TimersBeforeOnly,
    /// It orders the ready attempts by their keys alone.
    ByKey,
    /// It answers no next ready instant.
    NoNext,
    /// It gives an attempt as ready before its ready instant.
    Early,
    /// It gives every ready attempt, however few were asked for.
    AnyCount,
    /// It gives a ready attempt of any kind, whatever kinds were asked for.
    AnyKind,
    /// It gives an attempt that was handed out as ready.
    HandedOutReady,
    /// It hands an attempt out whatever record the hand-out was made from.
    FromIgnored,
    /// It hands out an attempt that has ended.
    MarkIgnored,
    /// It keeps the record's write of a hand-out that it refuses as an attempt that does not wait.
    HandOutButKept,
    /// It marks an attempt handed out from a record above the one that it holds, and then refuses the hand-out as made from another record.
    OtherRecordButMarked,
    /// It removes each attempt's key and marks with its text when the run ends.
    KeyDropped,
    /// It leaves a run that ended unmarked as ended.
    EndUnmarked,
    /// It answers the engine's settlement of an attempt that the run never had as unknown, though the run has ended.
    UnknownAfterTheEnd,
    /// It answers a worker's settlement of an attempt that was never handed out as ended, where the attempt has ended.
    EndedBeforeUnknown,
    /// It answers a worker's settlement of an attempt that the run never had as ended, where the run has ended.
    EndedFirst,
    /// It answers a worker's settlement of an attempt that was never handed out as ended, where the run has ended and it keeps the attempt's row.
    EndedFirstOfKept,
    /// It reads a run's occurrences by its id alone, whatever its space.
    OneSpace,
    /// It gives the ready attempts of the runs that it is asked to leave out.
    LeftOutGiven,
    /// It gives the next ready instant among the attempts of the runs that it is asked to leave out too.
    NextOfLeftOut,
    /// It gives the ready attempts of every space.
    AnySpace,
    /// It takes the next occurrence where none of that number is recorded.
    Unrecorded,
    /// It keeps what a step made from another record writes, and then refuses it.
    OtherRecordWritesKept,
    /// It hands an attempt out from a record above the one that it holds.
    AboveHandedOut,
    /// It gives an attempt that the engine ended with no hand-out as ready.
    ReadyEnded,
    /// It gives the next ready instant among the waiting attempts of runs that ended too.
    NextOfEnded,
    /// It gives the next ready instant among the attempts of every space.
    NextAnySpace,
    /// It finds an attempt by its key in any space.
    AttemptAnySpace,
    /// It records a settlement for the first run of that id in any space.
    SettledAnySpace,
    /// It judges and ends an attempt of that key of any run of the space, whichever run a settlement names.
    SettledOfAnyRun,
    /// It takes a timer of that key of any run of the space, whichever run a firing names.
    FiredOfAnyRun,
    /// It takes a timer of that key of a run of that id in any space.
    FiredAnySpace,
    /// It moves the first limit of the attempt of a beat's key in every space.
    BeatInEverySpace,
    /// It removes, as a write of `KeptRuns` ends a run, what each run of that id goes on from in every space.
    EndInEverySpace,
    /// It removes, as a step ends a run, what each other run of the space goes on from.
    StepEndsItsSpace,
    /// It gives, as the last occurrence taken of each live run, that of the first run of its id in any space.
    TakenAnySpace,
    /// It gives the live runs of a space with their ids in the order down.
    LiveIdsDown,
    /// It gives the timers of one instant with their keys in the order down.
    TimersKeysDown,
    /// It gives each attempt whose first limit is its deadline as lost, at that instant.
    LostOnly,
    /// It gives each attempt that is lost first as past its deadline, at that instant.
    DeadlineOnly,
    /// It leaves out of the limits each attempt that waits.
    NoWait,
    /// It gives the limits before the instant asked for, and not one at it.
    BeforeOnly,
    /// It gives no next limit.
    LimitsNoNext,
    /// It orders the limits by their keys first.
    LimitsByKey,
    /// It orders the limits of one instant by their spaces, then their keys.
    LimitsBySpace,
    /// It orders the limits of one instant by their keys, down.
    LimitsKeysDown,
    /// It gives the limit of an attempt that was settled.
    LimitOfSettled,
    /// It gives the limit of an attempt of a run that ended.
    LimitOfEndedRun,
    /// It gives the limits of the first space alone.
    LimitsOneSpace,
    /// It keeps, as the first limit of an attempt that it hands out, the limit of one handed out to a worker, whoever it was handed out to.
    HandOutLimitIgnored,
    /// It answers a beat as kept, and moves nothing.
    BeatIgnored,
    /// It answers a beat of an attempt that was never handed out as kept.
    BeatOfAnyAttempt,
    /// It keeps a beat of an attempt that was settled.
    BeatAfterTheEnd,
    /// It answers a beat of an attempt that was never handed out as ended, where its run has ended.
    BeatEndedFirst,
    /// It keeps a beat of an attempt whose first limit is at or before the beat's instant.
    BeatPastItsLimit,
    /// It moves the first limit of an attempt at a beat as though it was handed out to a worker, whatever limit it keeps.
    BeatMovesEveryLimit,
    /// It finds the attempt of a beat by its key in any space.
    BeatAnySpace,
    /// It answers a beat of an attempt that ended, and was never handed out, as ended.
    BeatEndedBeforeHandOut,
    /// It answers a message of a run that it does not keep as of a run that has ended.
    MessageEndedOfNone,
    /// It records a message of a run that has ended.
    MessageAfterTheEnd,
    /// It answers a message as recorded, and drops it.
    MessageDropped,
    /// It records the first message of an id alone, and answers each after it by the first's number.
    MessageOnce,
    /// It records a message in the place of the run's last occurrence.
    MessageOverLast,
    /// It records a message for the first run of that id in any space.
    MessageAnySpace,
    /// It keeps a run that is sent a message before any step of it as one whose first occurrence, the start's `started`, is taken.
    MessageTakesTheStart,
    /// It keeps a step that settles an attempt at the work of a mounted process, and drops the settlement.
    NoRunnerDropped,
    /// It records that settlement numbered next after the occurrence that the step took, whatever was recorded since.
    NoRunnerAfterTaken,
    /// It numbers each such settlement of one step as the first, so that the last alone is held.
    NoRunnersOneNumber,
    /// It records that settlement at the instant of the occurrence that the step took.
    NoRunnerEarly,
    /// It takes that settlement with the step.
    NoRunnerTaken,
}
