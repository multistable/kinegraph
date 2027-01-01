// SPDX-License-Identifier: Apache-2.0
//! What the module writes: a step, a settlement's recording, a timer's firing, a message's recording, a hand-out and a beat, each one transaction of two calls, the first of which locks and reads what the write is judged by and the second makes it and commits; and the clearing of a run as it ends, which the store's end of a run sends inside its own transaction.
//!
//! Each takes the lock of the live writes in its first call ([`Writing::live`]). The first of its own statements, for each but a beat, locks the run's row, which every write of a run that is kept takes first, so what the statements after it read of the run's own rows stays as they read it until the write ends. A beat locks its attempt's row alone, and reads no table of the store's: an attempt with no text is one of a run that ended.

use std::num::NonZeroU64;

use access::Space;
use kept_live_runs::instants::compared;
use kept_live_runs::{
    FirstLimit, HandOut, Marks, NotBeaten, NotFired, NotHandedOut, NotRecorded, NotSettled,
    NotStepped, StepWrite, Write,
};
use kept_runs::{NotRead, whole};
use postgres::Row;
use runs::{Attempt, AttemptKey, Instant, Message, Occurrence, RunId, Settled, TimerKey};

use super::reading::{attempt_of, coming, first_limit, one_of, progress};
use crate::asked::{Asked, Value};
use crate::calls::Writing;
use crate::gate::Gate;
use crate::moves::Names;
use crate::store::{self, Run};
use crate::unserved::{held, instant_of};

/// Makes `step` of the run of `space` that its record's write names, all of it or none of it, or answers why it is not kept.
///
/// First the run's row, locked, and its progress; then an `INSERT` for each attempt and each timer that the step writes, the recording of each settlement that it writes for want of a runner, the progress, taken, and the record's write, through the store, with the store's end of the run where the write ends it, which clears the progress too; and the commit.
pub(super) async fn stepped(
    gate: &Gate,
    names: &Names,
    space: &Space,
    step: &StepWrite,
) -> Result<(), NotStepped> {
    let run = Run::of(space, step.record().run()).ok_or(NotStepped::NotNext)?;
    let asked = [store::locking(names, run), coming(names, run)];
    let (writing, [kept, came]) = Writing::live(gate, asked).await?;
    let judged = step_judged(names, run, step, (&kept, &came));
    writing.concluded(judged.map(|asked| ((), asked))).await
}

/// Returns what makes `step` of `run`, judged by the run's row and its progress, or why it is not kept, in the port's order.
fn step_judged<'s>(
    names: &Names,
    run: Run<'s>,
    step: &'s StepWrite,
    (kept, came): (&[Row], &[Row]),
) -> Result<Vec<Asked<'s>>, NotStepped> {
    let (number, ended) = store::standing(kept)?.ok_or(NotStepped::NotNext)?;
    if ended {
        return Err(NotStepped::Ended);
    }
    let progress = progress(came)?;
    if !progress.takes(step.taken()) {
        return Err(NotStepped::NotNext);
    }
    let record =
        store::next_written(names, run, number, step.record())?.ok_or(NotStepped::OtherRecord)?;
    let mut asked = Vec::new();
    let mut next = progress.next();
    for write in step.writes() {
        match write {
            Write::Attempt(attempt) => asked.push(opened(names, run, attempt)?),
            Write::NoRunner(none) => {
                asked.extend(recorded(names, run, next, &none.occurrence(), none.at())?);
                next = next.saturating_add(1);
            }
            Write::Timer { key, at } => asked.push(run.asked(
                format!(
                    "INSERT INTO {timers} (space, run, key, at) VALUES ($1, $2, $3, $4)",
                    timers = names.timers,
                ),
                [Value::text(&key.0), Value::text(compared(*at))],
            )),
        }
    }
    asked.push(run.asked(
        format!(
            "INSERT INTO {progress} (space, run, taken, given) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (space, run) DO UPDATE SET taken = excluded.taken",
            progress = names.progress,
        ),
        [
            Value::Whole(whole(step.taken())?),
            Value::Whole(whole(progress.given())?),
        ],
    ));
    asked.extend(record);
    Ok(asked)
}

/// Records `settled` of the attempt `key` of `run` in `space` as the run's next occurrence, at `now`, and ends the attempt, or answers why it is not recorded.
///
/// First the run's row, locked, the attempt's marks, and the run's progress, for the run's next number; then the occurrence's `INSERT`, the progress, with that number as the last given, and the attempt's end; and the commit.
pub(super) async fn settled(
    gate: &Gate,
    names: &Names,
    space: &Space,
    run: &RunId,
    (key, settled): (&AttemptKey, &Settled),
    now: Instant,
) -> Result<NonZeroU64, NotSettled> {
    let run = Run::of(space, run).ok_or(NotSettled::Unknown)?;
    let asked = [
        store::locking(names, run),
        marking(names, run, key),
        coming(names, run),
    ];
    let (writing, [kept, marks, came]) = Writing::live(gate, asked).await?;
    let judged = settlement_judged(names, run, (key, settled), now, (&kept, &marks, &came));
    writing.concluded(judged).await
}

/// Returns the number of the occurrence that `settled` of the attempt `key` of `run` is recorded as at `now`, with what records it, judged by the run's row, the attempt's marks and the run's progress; or why it is not recorded, in the port's order.
fn settlement_judged<'s>(
    names: &Names,
    run: Run<'s>,
    (key, settled): (&'s AttemptKey, &Settled),
    now: Instant,
    (kept, marks, came): (&[Row], &[Row], &[Row]),
) -> Result<(NonZeroU64, Vec<Asked<'s>>), NotSettled> {
    let marks = marks_of(marks)?;
    let given = matches!(settled, Settled::Given(_));
    if given && marks.is_none_or(|marks| !marks.handed_out) {
        return Err(NotSettled::Unknown);
    }
    let (_, ended) = store::standing(kept)?.ok_or(NotSettled::Unknown)?;
    if ended {
        return Err(NotSettled::Ended);
    }
    if marks.ok_or(NotSettled::Unknown)?.ended {
        return Err(NotSettled::Ended);
    }
    let occurrence = Occurrence::AttemptSettled {
        key: key.clone(),
        settlement: settled.clone(),
    };
    let number = progress(came)?.next();
    let [recorded, noted] = recorded(names, run, number, &occurrence, now)?;
    let ended = run.asked(
        format!(
            "UPDATE {attempts} SET ended = true WHERE space = $1 AND run = $2 AND key = $3",
            attempts = names.attempts,
        ),
        [Value::text(&key.0)],
    );
    Ok((number, vec![recorded, noted, ended]))
}

/// Records that the timer `key` of `run` in `space` fired, as the run's next occurrence, at `now`, and removes the timer, or answers why it is not recorded.
///
/// First the run's row, locked, the timer, and the run's progress, for the run's next number; then the timer's removal, the occurrence's `INSERT`, and the progress, with that number as the last given; and the commit.
pub(super) async fn fired(
    gate: &Gate,
    names: &Names,
    space: &Space,
    run: &RunId,
    key: &TimerKey,
    now: Instant,
) -> Result<NonZeroU64, NotFired> {
    let run = Run::of(space, run).ok_or(NotFired::NotSet)?;
    let set = run.asked(
        format!(
            "SELECT key FROM {timers} WHERE space = $1 AND run = $2 AND key = ANY ($3)",
            timers = names.timers,
        ),
        [one_of(&key.0)],
    );
    let asked = [store::locking(names, run), set, coming(names, run)];
    let (writing, [kept, set, came]) = Writing::live(gate, asked).await?;
    let judged = firing_judged(names, run, key, now, (&kept, &set, &came));
    writing.concluded(judged).await
}

/// Returns the number of the occurrence that the firing of the timer `key` of `run` is recorded as at `now`, with what records it, judged by the run's row, the timer's and the run's progress; or why it is not recorded, in the port's order.
fn firing_judged<'f>(
    names: &Names,
    run: Run<'f>,
    key: &'f TimerKey,
    now: Instant,
    (kept, set, came): (&[Row], &[Row], &[Row]),
) -> Result<(NonZeroU64, Vec<Asked<'f>>), NotFired> {
    let (_, ended) = store::standing(kept)?.ok_or(NotFired::NotSet)?;
    if ended {
        return Err(NotFired::Ended);
    }
    if set.is_empty() {
        return Err(NotFired::NotSet);
    }
    let removed = run.asked(
        format!(
            "DELETE FROM {timers} WHERE space = $1 AND run = $2 AND key = $3",
            timers = names.timers,
        ),
        [Value::text(&key.0)],
    );
    let occurrence = Occurrence::TimerFired { key: key.clone() };
    let number = progress(came)?.next();
    let [recorded, noted] = recorded(names, run, number, &occurrence, now)?;
    Ok((number, vec![removed, recorded, noted]))
}

/// Records `message`, sent to `run` in `space`, as the run's next occurrence, at `now`, or answers why it is not recorded.
///
/// First the run's row, locked, and the run's progress, for the run's next number; then the occurrence's `INSERT`, and the progress, with that number as the last given; and the commit.
pub(super) async fn messaged(
    gate: &Gate,
    names: &Names,
    space: &Space,
    run: &RunId,
    message: &Message,
    now: Instant,
) -> Result<NonZeroU64, NotRecorded> {
    let run = Run::of(space, run).ok_or(NotRecorded::NotKept)?;
    let asked = [store::locking(names, run), coming(names, run)];
    let (writing, [kept, came]) = Writing::live(gate, asked).await?;
    let judged = message_judged(names, run, message, now, (&kept, &came));
    writing.concluded(judged).await
}

/// Returns the number of the occurrence that `message`, sent to `run`, is recorded as at `now`, with what records it, judged by the run's row and its progress; or why it is not recorded, in the port's order.
fn message_judged<'m>(
    names: &Names,
    run: Run<'m>,
    message: &Message,
    now: Instant,
    (kept, came): (&[Row], &[Row]),
) -> Result<(NonZeroU64, Vec<Asked<'m>>), NotRecorded> {
    let (_, ended) = store::standing(kept)?.ok_or(NotRecorded::NotKept)?;
    if ended {
        return Err(NotRecorded::Ended);
    }
    let occurrence = Occurrence::Message(message.clone());
    let number = progress(came)?.next();
    let [recorded, noted] = recorded(names, run, number, &occurrence, now)?;
    Ok((number, vec![recorded, noted]))
}

/// Hands out the attempt of `hand_out` of the run of `space` that its record's write names, and writes the record, or answers why it is not handed out.
///
/// First the run's row, locked, and the attempt's marks; then the record's write, through the store, and the attempt's mark of its hand-out, with the first limit that the hand-out carries; and the commit.
pub(super) async fn handed(
    gate: &Gate,
    names: &Names,
    space: &Space,
    hand_out: &HandOut,
) -> Result<(), NotHandedOut> {
    let run = Run::of(space, hand_out.record().run()).ok_or(NotHandedOut::NotWaiting)?;
    let asked = [
        store::locking(names, run),
        marking(names, run, hand_out.attempt()),
    ];
    let (writing, [kept, marks]) = Writing::live(gate, asked).await?;
    let judged = hand_out_judged(names, run, hand_out, (&kept, &marks));
    writing.concluded(judged.map(|asked| ((), asked))).await
}

/// Returns what makes `hand_out` of an attempt of `run`, judged by the run's row and the attempt's marks, or why the attempt is not handed out, in the port's order.
fn hand_out_judged<'h>(
    names: &Names,
    run: Run<'h>,
    hand_out: &'h HandOut,
    (kept, marks): (&[Row], &[Row]),
) -> Result<Vec<Asked<'h>>, NotHandedOut> {
    let (number, ended) = store::standing(kept)?.ok_or(NotHandedOut::NotWaiting)?;
    if ended {
        return Err(NotHandedOut::Ended);
    }
    if !marks_of(marks)?.is_some_and(Marks::waits) {
        return Err(NotHandedOut::NotWaiting);
    }
    let mut asked = store::next_written(names, run, number, hand_out.record())?
        .ok_or(NotHandedOut::OtherRecord)?;
    let first = hand_out.first_limit();
    asked.push(run.asked(
        format!(
            "UPDATE {attempts} SET handed_out_at = $4, first_limit = $5, first_limit_at = $6 \
             WHERE space = $1 AND run = $2 AND key = $3",
            attempts = names.attempts,
        ),
        [
            Value::text(&hand_out.attempt().0),
            Value::text(hand_out.at().to_string()),
            Value::text(first.limit.word()),
            Value::text(compared(first.at)),
        ],
    ));
    Ok(asked)
}

/// Keeps a beat at `at` of the attempt `key` of `space`, or answers why it is not kept.
///
/// First the attempt's row, locked, with its marks, its text and its first limit; then the first limit that [`FirstLimit::beaten`] gives for the beat; and the commit.
pub(super) async fn beaten(
    gate: &Gate,
    names: &Names,
    space: &Space,
    key: &AttemptKey,
    at: Instant,
) -> Result<(), NotBeaten> {
    let standing = Asked {
        text: format!(
            "SELECT handed_out_at, ended, attempt, first_limit, first_limit_at FROM {attempts} \
             WHERE space = $1 AND key = ANY ($2) FOR UPDATE",
            attempts = names.attempts,
        ),
        values: vec![Value::text(space.as_str()), one_of(&key.0)],
    };
    let (writing, [rows]) = Writing::live(gate, [standing]).await?;
    let judged = beat_judged(&rows, at).map(|first| {
        let keeping = Asked {
            text: format!(
                "UPDATE {attempts} SET first_limit = $3, first_limit_at = $4 \
                 WHERE space = $1 AND key = $2",
                attempts = names.attempts,
            ),
            values: vec![
                Value::text(space.as_str()),
                Value::text(&key.0),
                Value::text(first.limit.word()),
                Value::text(compared(first.at)),
            ],
        };
        ((), vec![keeping])
    });
    writing.concluded(judged).await
}

/// Returns the first limit of an attempt after a beat of it at `at`, judged by the attempt's row, or why the beat is not kept, in the port's order.
fn beat_judged(rows: &[Row], at: Instant) -> Result<FirstLimit, NotBeaten> {
    let row = rows.first().ok_or(NotBeaten::Unknown)?;
    let handed_out_at: Option<&str> = held(row.try_get(0))?;
    let handed_out_at = handed_out_at.ok_or(NotBeaten::Unknown)?;
    let ended: bool = held(row.try_get(1))?;
    let text: Option<&str> = held(row.try_get(2))?;
    let text = text.filter(|_| !ended).ok_or(NotBeaten::Ended)?;
    let first = first_limit(row, (3, 4))?;
    if first.at <= at {
        return Err(NotBeaten::Ended);
    }
    let timeout_seconds = attempt_of(text)?.timeout_seconds;
    Ok(first.beaten(instant_of(handed_out_at)?, at, timeout_seconds))
}

/// Returns what removes what `run` goes on from (local §5): its occurrences, its timers and its progress; and its attempts' texts, while each attempt's key and its marks stay. Four statements. It is called by the store's end of a run alone, so that every way a run ends clears it, and an attempt with no text is one of a run that ended.
pub(crate) fn cleared<'r>(names: &Names, run: Run<'r>) -> [Asked<'r>; 4] {
    [
        format!(
            "DELETE FROM {occurrences} WHERE space = $1 AND run = $2",
            occurrences = names.occurrences,
        ),
        format!(
            "DELETE FROM {timers} WHERE space = $1 AND run = $2",
            timers = names.timers,
        ),
        format!(
            "DELETE FROM {progress} WHERE space = $1 AND run = $2",
            progress = names.progress,
        ),
        format!(
            "UPDATE {attempts} SET attempt = NULL WHERE space = $1 AND run = $2",
            attempts = names.attempts,
        ),
    ]
    .map(|text| run.asked(text, []))
}

/// Returns what keeps `attempt`, which a step of `run` opens: neither handed out nor ended, ready from its `not_before`, with its wait as its first limit and its text.
fn opened<'a>(names: &Names, run: Run<'a>, attempt: &'a Attempt) -> Result<Asked<'a>, NotRead> {
    let text = serde_json::to_string(attempt).map_err(|_| NotRead::Unavailable)?;
    let waits = FirstLimit::waiting(attempt);
    Ok(run.asked(
        format!(
            "INSERT INTO {attempts} (space, run, key, kind, version, ready_at, handed_out_at, \
             ended, first_limit, first_limit_at, attempt) \
             VALUES ($1, $2, $3, $4, $5, $6, NULL, false, $7, $8, $9)",
            attempts = names.attempts,
        ),
        [
            Value::text(&attempt.key.0),
            Value::text(&attempt.kind.0),
            Value::text(&attempt.version.0),
            Value::text(compared(attempt.not_before)),
            Value::text(waits.limit.word()),
            Value::text(compared(waits.at)),
            Value::text(text),
        ],
    ))
}

/// Returns what records `occurrence` of `run` at `now` numbered `number`, and what notes that number as the last given.
fn recorded<'r>(
    names: &Names,
    run: Run<'r>,
    number: NonZeroU64,
    occurrence: &Occurrence,
    now: Instant,
) -> Result<[Asked<'r>; 2], NotRead> {
    let text = serde_json::to_string(occurrence).map_err(|_| NotRead::Unavailable)?;
    let number = Value::Whole(whole(number)?);
    let recorded = run.asked(
        format!(
            "INSERT INTO {occurrences} (space, run, number, at, occurrence) \
             VALUES ($1, $2, $3, $4, $5)",
            occurrences = names.occurrences,
        ),
        [
            number.clone(),
            Value::text(now.to_string()),
            Value::text(text),
        ],
    );
    let noted = run.asked(
        format!(
            "INSERT INTO {progress} (space, run, taken, given) VALUES ($1, $2, 0, $3) \
             ON CONFLICT (space, run) DO UPDATE SET given = excluded.given",
            progress = names.progress,
        ),
        [number],
    );
    Ok([recorded, noted])
}

/// Returns what asks for the marks of the attempt `key` of `run`, whose answer [`marks_of`] reads.
fn marking<'m>(names: &Names, run: Run<'m>, key: &'m AttemptKey) -> Asked<'m> {
    run.asked(
        format!(
            "SELECT handed_out_at IS NOT NULL, ended FROM {attempts} \
             WHERE space = $1 AND run = $2 AND key = ANY ($3)",
            attempts = names.attempts,
        ),
        [one_of(&key.0)],
    )
}

/// Returns the marks of an attempt, or none where its run holds no such attempt, from the answer of [`marking`].
fn marks_of(rows: &[Row]) -> Result<Option<Marks>, NotRead> {
    (rows.first())
        .map(|row| {
            Ok(Marks {
                handed_out: held(row.try_get(0))?,
                ended: held(row.try_get(1))?,
            })
        })
        .transpose()
}
