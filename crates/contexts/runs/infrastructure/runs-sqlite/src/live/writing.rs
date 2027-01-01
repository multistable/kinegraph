// SPDX-License-Identifier: Apache-2.0
//! What the module writes: a step, a settlement's recording, a timer's firing, a message's recording, a hand-out and a beat, each one transaction that takes the write lock at its start; and the clearing of a run as it ends, which the store's end of a run calls inside its own transaction.

use std::num::NonZeroU64;

use access::Space;
use kept_live_runs::instants::compared;
use kept_live_runs::{
    FirstLimit, HandOut, Marks, NotBeaten, NotFired, NotHandedOut, NotRecorded, NotSettled,
    NotStepped, Progress, StepWrite, Write,
};
use kept_runs::{NotRead, whole};
use runs::{Attempt, AttemptKey, Instant, Message, Occurrence, RunId, Settled, TimerKey};
use sqlite::{Connection, OptionalExtension, Transaction, params, write};

use super::reading::attempt_of;
use crate::store::{self, Written, failed};

/// Makes `step` of the run of `space` that its record's write names, all of it or none of it, or answers why it is not kept; [`NotRead`] where what it reads cannot be read back as it was kept, or SQLite fails it otherwise, and a transaction that is not committed rolls back as it is dropped.
///
/// The run's digest and ended mark; the run's progress; the record's write, through the store; an `INSERT` for each attempt and each timer that the step writes, and the recording of each settlement that it writes for want of a runner; the progress, taken; where the write ends the run, the store's end of it; and the commit.
pub(super) fn stepped(
    connection: &mut Connection,
    space: &Space,
    step: &StepWrite,
) -> Result<Result<(), NotStepped>, NotRead> {
    let writing = write(connection).map_err(|error| failed(&error))?;
    let record = step.record();
    let run = record.run();
    let Some((_, ended)) = store::run_of(&writing, space, run)? else {
        return Ok(Err(NotStepped::NotNext));
    };
    if ended {
        return Ok(Err(NotStepped::Ended));
    }
    let progress = progress(&writing, space, run)?;
    let next = step.taken();
    if !progress.takes(next) {
        return Ok(Err(NotStepped::NotNext));
    }
    let write = record.record();
    match store::record_written(
        &writing,
        space,
        run,
        record.made_from(),
        write.number,
        &write.parts,
    )? {
        Written::Made => {}
        Written::OtherRecord => return Ok(Err(NotStepped::OtherRecord)),
        Written::Ended => return Ok(Err(NotStepped::Ended)),
    }
    for each in step.writes() {
        match each {
            Write::Attempt(attempt) => opened(&writing, space, run, attempt)?,
            Write::NoRunner(none) => {
                recorded(&writing, space, run, &none.occurrence(), none.at())?;
            }
            Write::Timer { key, at } => {
                writing
                    .execute(
                        "INSERT INTO runs_timers (space, run, key, at) VALUES (?1, ?2, ?3, ?4)",
                        params![space.as_str(), run.0, key.0, compared(*at)],
                    )
                    .map_err(|error| failed(&error))?;
            }
        }
    }
    writing
        .execute(
            "INSERT INTO runs_progress (space, run, taken, given) VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (space, run) DO UPDATE SET taken = excluded.taken",
            params![
                space.as_str(),
                run.0,
                whole(next)?,
                whole(progress.given())?
            ],
        )
        .map_err(|error| failed(&error))?;
    if write.ends {
        store::run_ended(&writing, space, run)?;
    }
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(()))
}

/// Records `settled` of the attempt `key` of `run` in `space` as the run's next occurrence, at `now`, and ends the attempt, or answers why it is not recorded, in the port's order; [`NotRead`] as [`stepped`] says.
///
/// The attempt's marks; the run's digest and ended mark; its progress, for the run's next number; the occurrence's `INSERT`; the progress, with that number as the last given; the attempt's end; and the commit.
pub(super) fn settled(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
    (key, settled): (&AttemptKey, &Settled),
    now: Instant,
) -> Result<Result<NonZeroU64, NotSettled>, NotRead> {
    let writing = write(connection).map_err(|error| failed(&error))?;
    let marks = marks(&writing, space, run, key)?;
    let given = matches!(settled, Settled::Given(_));
    if given && marks.is_none_or(|marks| !marks.handed_out) {
        return Ok(Err(NotSettled::Unknown));
    }
    let Some((_, ended)) = store::run_of(&writing, space, run)? else {
        return Ok(Err(NotSettled::Unknown));
    };
    if ended {
        return Ok(Err(NotSettled::Ended));
    }
    let Some(marks) = marks else {
        return Ok(Err(NotSettled::Unknown));
    };
    if marks.ended {
        return Ok(Err(NotSettled::Ended));
    }
    let occurrence = Occurrence::AttemptSettled {
        key: key.clone(),
        settlement: settled.clone(),
    };
    let number = recorded(&writing, space, run, &occurrence, now)?;
    writing
        .execute(
            "UPDATE runs_attempts SET ended = 1 WHERE space = ?1 AND key = ?2",
            params![space.as_str(), key.0],
        )
        .map_err(|error| failed(&error))?;
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(number))
}

/// Records that the timer `key` of `run` in `space` fired, as the run's next occurrence, at `now`, and removes the timer, or answers why it is not recorded; [`NotRead`] as [`stepped`] says.
///
/// The run's digest and ended mark; the timer's removal; its progress, for the run's next number; the occurrence's `INSERT`; the progress, with that number as the last given; and the commit.
pub(super) fn fired(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
    key: &TimerKey,
    now: Instant,
) -> Result<Result<NonZeroU64, NotFired>, NotRead> {
    let writing = write(connection).map_err(|error| failed(&error))?;
    let Some((_, ended)) = store::run_of(&writing, space, run)? else {
        return Ok(Err(NotFired::NotSet));
    };
    if ended {
        return Ok(Err(NotFired::Ended));
    }
    let removed = writing
        .execute(
            "DELETE FROM runs_timers WHERE space = ?1 AND run = ?2 AND key = ?3",
            params![space.as_str(), run.0, key.0],
        )
        .map_err(|error| failed(&error))?;
    if removed == 0 {
        return Ok(Err(NotFired::NotSet));
    }
    let occurrence = Occurrence::TimerFired { key: key.clone() };
    let number = recorded(&writing, space, run, &occurrence, now)?;
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(number))
}

/// Records `message`, sent to `run` in `space`, as the run's next occurrence, at `now`, or answers why it is not recorded; [`NotRead`] as [`stepped`] says.
///
/// The run's digest and ended mark; its progress, for the run's next number; the occurrence's `INSERT`; the progress, with that number as the last given; and the commit.
pub(super) fn messaged(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
    message: &Message,
    now: Instant,
) -> Result<Result<NonZeroU64, NotRecorded>, NotRead> {
    let writing = write(connection).map_err(|error| failed(&error))?;
    let Some((_, ended)) = store::run_of(&writing, space, run)? else {
        return Ok(Err(NotRecorded::NotKept));
    };
    if ended {
        return Ok(Err(NotRecorded::Ended));
    }
    let occurrence = Occurrence::Message(message.clone());
    let number = recorded(&writing, space, run, &occurrence, now)?;
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(number))
}

/// Hands out the attempt of `hand_out` of the run of `space` that its record's write names, and writes the record, or answers why it is not handed out; [`NotRead`] as [`stepped`] says.
///
/// The run's digest and ended mark; the attempt's marks; the record's write, through the store; the attempt's mark of its hand-out, with the first limit that the hand-out carries; and the commit.
pub(super) fn handed(
    connection: &mut Connection,
    space: &Space,
    hand_out: &HandOut,
) -> Result<Result<(), NotHandedOut>, NotRead> {
    let writing = write(connection).map_err(|error| failed(&error))?;
    let record = hand_out.record();
    let run = record.run();
    let Some((_, ended)) = store::run_of(&writing, space, run)? else {
        return Ok(Err(NotHandedOut::NotWaiting));
    };
    if ended {
        return Ok(Err(NotHandedOut::Ended));
    }
    let key = hand_out.attempt();
    if !marks(&writing, space, run, key)?.is_some_and(Marks::waits) {
        return Ok(Err(NotHandedOut::NotWaiting));
    }
    let write = record.record();
    match store::record_written(
        &writing,
        space,
        run,
        record.made_from(),
        write.number,
        &write.parts,
    )? {
        Written::Made => {}
        Written::OtherRecord => return Ok(Err(NotHandedOut::OtherRecord)),
        Written::Ended => return Ok(Err(NotHandedOut::Ended)),
    }
    let first = hand_out.first_limit();
    writing
        .execute(
            "UPDATE runs_attempts SET handed_out_at = ?3, first_limit = ?4, first_limit_at = ?5 \
             WHERE space = ?1 AND key = ?2",
            params![
                space.as_str(),
                key.0,
                hand_out.at().to_string(),
                first.limit.word(),
                compared(first.at)
            ],
        )
        .map_err(|error| failed(&error))?;
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(()))
}

/// What a beat reads of an attempt's row, each as the table writes it: its instant of its hand-out, its ended mark, its text, and its first limit with its instant.
type Beaten = (Option<String>, i64, Option<String>, String, String);

/// Keeps a beat at `at` of the attempt `key` of `space`, or answers why it is not kept, in the port's order; [`NotRead`] as [`stepped`] says.
///
/// The attempt's row, with its marks, its text and its first limit; where the beat is kept, the first limit that [`FirstLimit::beaten`] gives for it; and the commit. An attempt with no text is one of a run that ended, so it reads no table of the store's.
pub(super) fn beaten(
    connection: &mut Connection,
    space: &Space,
    key: &AttemptKey,
    at: Instant,
) -> Result<Result<(), NotBeaten>, NotRead> {
    let writing = write(connection).map_err(|error| failed(&error))?;
    let row: Option<Beaten> = writing
        .query_row(
            "SELECT handed_out_at, ended, attempt, first_limit, first_limit_at \
             FROM runs_attempts WHERE space = ?1 AND key = ?2",
            params![space.as_str(), key.0],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()
        .map_err(|error| failed(&error))?;
    let Some((Some(handed_out_at), ended, text, limit, limit_at)) = row else {
        return Ok(Err(NotBeaten::Unknown));
    };
    let ended = store::ended_of(ended)?;
    let Some(text) = text.filter(|_| !ended) else {
        return Ok(Err(NotBeaten::Ended));
    };
    let first = FirstLimit::written(&limit, &limit_at).ok_or(NotRead::Unreadable)?;
    if first.at <= at {
        return Ok(Err(NotBeaten::Ended));
    }
    let handed_out_at: Instant = handed_out_at.parse().map_err(|_| NotRead::Unreadable)?;
    let attempt = attempt_of(&text)?;
    let beaten = first.beaten(handed_out_at, at, attempt.timeout_seconds);
    writing
        .execute(
            "UPDATE runs_attempts SET first_limit = ?3, first_limit_at = ?4 \
             WHERE space = ?1 AND key = ?2",
            params![
                space.as_str(),
                key.0,
                beaten.limit.word(),
                compared(beaten.at)
            ],
        )
        .map_err(|error| failed(&error))?;
    writing.commit().map_err(|error| failed(&error))?;
    Ok(Ok(()))
}

/// Removes what `run` in `space` goes on from, in the transaction `writing` that ends it (local §5): its occurrences, its timers and its progress; and its attempts' texts, while each attempt's key and its marks stay. Four statements. It is called by the store's end of a run alone, so that every way a run ends clears it, and an attempt with no text is one of a run that ended.
///
/// # Errors
///
/// [`NotRead::Unavailable`] where SQLite fails a statement, and [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept.
pub(crate) fn cleared(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
) -> Result<(), NotRead> {
    let key = params![space.as_str(), run.0];
    for statement in [
        "DELETE FROM runs_occurrences WHERE space = ?1 AND run = ?2",
        "DELETE FROM runs_timers WHERE space = ?1 AND run = ?2",
        "DELETE FROM runs_progress WHERE space = ?1 AND run = ?2",
        "UPDATE runs_attempts SET attempt = NULL WHERE space = ?1 AND run = ?2",
    ] {
        writing
            .execute(statement, key)
            .map_err(|error| failed(&error))?;
    }
    Ok(())
}

/// Keeps `attempt`, which a step of `run` in `space` opens: neither handed out nor ended, ready from its `not_before`, with its wait as its first limit and its text.
fn opened(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
    attempt: &Attempt,
) -> Result<(), NotRead> {
    let text = serde_json::to_string(attempt).map_err(|_| NotRead::Unavailable)?;
    let waits = FirstLimit::waiting(attempt);
    writing
        .execute(
            "INSERT INTO runs_attempts \
             (space, key, run, kind, version, ready_at, handed_out_at, ended, \
             first_limit, first_limit_at, attempt) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, 0, ?7, ?8, ?9)",
            params![
                space.as_str(),
                attempt.key.0,
                run.0,
                attempt.kind.0,
                attempt.version.0,
                compared(attempt.not_before),
                waits.limit.word(),
                compared(waits.at),
                text
            ],
        )
        .map_err(|error| failed(&error))?;
    Ok(())
}

/// Records `occurrence` of `run` in `space` at `now`, numbered the run's last plus one, and notes that number as the last given; returns it.
fn recorded(
    writing: &Transaction<'_>,
    space: &Space,
    run: &RunId,
    occurrence: &Occurrence,
    now: Instant,
) -> Result<NonZeroU64, NotRead> {
    let number = progress(writing, space, run)?.next();
    let text = serde_json::to_string(occurrence).map_err(|_| NotRead::Unavailable)?;
    writing
        .execute(
            "INSERT INTO runs_occurrences (space, run, number, at, occurrence) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![space.as_str(), run.0, whole(number)?, now.to_string(), text],
        )
        .map_err(|error| failed(&error))?;
    writing
        .execute(
            "INSERT INTO runs_progress (space, run, taken, given) VALUES (?1, ?2, 0, ?3) \
             ON CONFLICT (space, run) DO UPDATE SET given = excluded.given",
            params![space.as_str(), run.0, whole(number)?],
        )
        .map_err(|error| failed(&error))?;
    Ok(number)
}

/// Returns how far `run` in `space` came: as its start left it where the table holds no row of it. One statement.
pub(super) fn progress(
    reading: &Transaction<'_>,
    space: &Space,
    run: &RunId,
) -> Result<Progress, NotRead> {
    let row: Option<(i64, i64)> = reading
        .query_row(
            "SELECT taken, given FROM runs_progress WHERE space = ?1 AND run = ?2",
            params![space.as_str(), run.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    row.map_or(Ok(Progress::AT_START), |(taken, given)| {
        Progress::written(taken, given).ok_or(NotRead::Unreadable)
    })
}

/// Returns the marks of the attempt `key` of `run` in `space`, or none where the run holds no such attempt: one statement.
fn marks(
    reading: &Transaction<'_>,
    space: &Space,
    run: &RunId,
    key: &AttemptKey,
) -> Result<Option<Marks>, NotRead> {
    let row: Option<(Option<String>, i64)> = reading
        .query_row(
            "SELECT handed_out_at, ended FROM runs_attempts WHERE space = ?1 AND key = ?2 AND run = ?3",
            params![space.as_str(), key.0, run.0],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    row.map(|(handed_out_at, ended)| {
        Ok(Marks {
            handed_out: handed_out_at.is_some(),
            ended: store::ended_of(ended)?,
        })
    })
    .transpose()
}
