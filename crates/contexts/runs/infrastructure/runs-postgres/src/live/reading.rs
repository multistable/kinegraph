// SPDX-License-Identifier: Apache-2.0
//! What the module reads: the live runs, a run's occurrences, the timers whose instant came, the attempts that a worker may be handed, the attempts whose first limit came, and one attempt. Each is one [`read`], whose statements go together, in one round trip, and which is ended before a row of it is judged; each row is read as the port's type, or answered as [`NotRead::Unreadable`] where it does not hold what was kept.

use std::collections::BTreeMap;

use access::Space;
use graphs::KindAndVersion;
use kept_live_runs::instants::{compared, instant_of};
use kept_live_runs::{
    FirstLimit, KeptAttempt, KeptLimit, KeptTimer, Limits, LiveRun, Occurrences, Progress,
    ReadyAttempt, ReadyAttempts, Recorded, Timers,
};
use kept_runs::{NotRead, counted};
use postgres::Row;
use runs::{Attempt, AttemptKey, Instant, MaxJobs, RunId, TimerKey};

use crate::asked::{Asked, Value, can_be_kept};
use crate::calls::read;
use crate::gate::Gate;
use crate::moves::Names;
use crate::store::{self, Run};
use crate::unserved::{self, held};

/// Returns each live run of the store, in every space, in the order of their spaces and then of their ids, with the digest of its revision and the number of the last occurrence taken: the store's live runs, and how far every run came.
pub(super) async fn live(gate: &Gate, names: &Names) -> Result<Vec<LiveRun>, NotRead> {
    let came = Asked {
        text: format!(
            "SELECT taken, given, space, run FROM {progress}",
            progress = names.progress,
        ),
        values: Vec::new(),
    };
    let [runs, came] = read(gate, [store::living(names), came]).await?;
    let came = (came.iter())
        .map(|row| {
            Ok((
                (held(row.try_get(2))?, held(row.try_get(3))?),
                came_to(row)?,
            ))
        })
        .collect::<Result<BTreeMap<(&str, &str), Progress>, NotRead>>()?;
    let runs = store::live_runs(&runs)?.into_iter();
    Ok(runs
        .map(|(space, run, revision)| LiveRun {
            taken: (came.get(&(space.as_str(), run.0.as_str())))
                .and_then(|progress| progress.taken()),
            space,
            run,
            revision,
        })
        .collect())
}

/// Returns the occurrences of the live run `run` of `space`, from the start's `started`, in the order of their numbers, with the number of the last taken; none where no live run of that id is kept there. The run's revision and ended mark, its first occurrence, its later ones and its progress.
///
/// A live run whose first occurrence is not there is [`NotRead::Unreadable`], since every start keeps one and only its run's end takes it away.
pub(super) async fn occurrences(
    gate: &Gate,
    names: &Names,
    space: &Space,
    run: &RunId,
) -> Result<Occurrences, NotRead> {
    let Some(run) = Run::of(space, run) else {
        return Ok(Occurrences::default());
    };
    let later = run.asked(
        format!(
            "SELECT number, at, occurrence FROM {occurrences} \
             WHERE space = $1 AND run = $2 ORDER BY number",
            occurrences = names.occurrences,
        ),
        [],
    );
    let asked = [
        store::running(names, run),
        store::beginning(names, run),
        later,
        coming(names, run),
    ];
    let [kept, first, later, came] = read(gate, asked).await?;
    if !matches!(store::run_of(&kept)?, Some((_, false))) {
        return Ok(Occurrences::default());
    }
    let (occurrence, at) = store::first_occurrence(&first)?.ok_or(NotRead::Unreadable)?;
    let started = Recorded {
        number: Progress::AT_START.given(),
        at,
        occurrence,
    };
    let later = later.iter().map(|row| {
        let text: &str = held(row.try_get(2))?;
        Ok(Recorded {
            number: counted(held(row.try_get(0))?)?,
            at: unserved::instant_of(held(row.try_get(1))?)?,
            occurrence: nesting::read_json(text.as_bytes()).map_err(|_| NotRead::Unreadable)?,
        })
    });
    Ok(Occurrences {
        taken: progress(&came)?.taken(),
        recorded: std::iter::once(Ok(started))
            .chain(later)
            .collect::<Result<_, NotRead>>()?,
    })
}

/// Returns each timer of the store whose instant came at or before `until`, in the order of their instants and then of their keys, and the instant of the first after it: two statements over `runs_timers_in_order`.
pub(super) async fn timers(gate: &Gate, names: &Names, until: Instant) -> Result<Timers, NotRead> {
    let until = compared(until);
    let came = Asked {
        text: format!(
            "SELECT space, run, key, at FROM {timers} WHERE at <= $1 ORDER BY at, key, space, run",
            timers = names.timers,
        ),
        values: vec![Value::text(&until)],
    };
    let next = Asked {
        text: format!(
            "SELECT at FROM {timers} WHERE at > $1 ORDER BY at LIMIT 1",
            timers = names.timers,
        ),
        values: vec![Value::text(&until)],
    };
    let [came, next] = read(gate, [came, next]).await?;
    let came = came.iter().map(|row| {
        let space: &str = held(row.try_get(0))?;
        Ok(KeptTimer {
            space: space.parse().map_err(|_| NotRead::Unreadable)?,
            run: RunId(held(row.try_get(1))?),
            key: TimerKey(held(row.try_get(2))?),
            at: at_of(row, 3)?,
        })
    });
    Ok(Timers {
        came: came.collect::<Result<_, NotRead>>()?,
        next: next_of(&next)?,
    })
}

/// Returns each attempt of the store that has not ended, of a run that has not ended, whose first limit came at or before `until`, by the limit's instant, then the key, then the space, and the first such instant after it: two statements over `runs_attempts_by_first_limit`.
pub(super) async fn limits(gate: &Gate, names: &Names, until: Instant) -> Result<Limits, NotRead> {
    let until = compared(until);
    let passed = Asked {
        text: format!(
            "SELECT space, run, key, first_limit, first_limit_at FROM {attempts} \
             WHERE NOT ended AND attempt IS NOT NULL AND first_limit_at <= $1 \
             ORDER BY first_limit_at, key, space",
            attempts = names.attempts,
        ),
        values: vec![Value::text(&until)],
    };
    let next = Asked {
        text: format!(
            "SELECT first_limit_at FROM {attempts} \
             WHERE NOT ended AND attempt IS NOT NULL AND first_limit_at > $1 \
             ORDER BY first_limit_at LIMIT 1",
            attempts = names.attempts,
        ),
        values: vec![Value::text(&until)],
    };
    let [passed, next] = read(gate, [passed, next]).await?;
    let passed = passed.iter().map(|row| {
        let space: &str = held(row.try_get(0))?;
        Ok(KeptLimit {
            space: space.parse().map_err(|_| NotRead::Unreadable)?,
            run: RunId(held(row.try_get(1))?),
            key: AttemptKey(held(row.try_get(2))?),
            first: first_limit(row, (3, 4))?,
        })
    });
    Ok(Limits {
        passed: passed.collect::<Result<_, NotRead>>()?,
        next: next_of(&next)?,
    })
}

/// Returns at most `at_most` attempts of live runs of `space` that are not among `leaving_out`, of a kind among `kinds`, neither handed out nor ended, whose ready instant came at or before `now`, by their ready instants and then their keys; and the earliest ready instant after `now` among such attempts of those kinds: two statements over `runs_attempts_waiting`.
///
/// The kinds and the runs that are left out are each bound as lists, so no count of them reaches the most values that a statement takes; what no row can hold is in neither, since no attempt is of such a kind or of such a run.
pub(super) async fn ready(
    gate: &Gate,
    names: &Names,
    space: &Space,
    kinds: &[KindAndVersion],
    (now, at_most): (Instant, MaxJobs),
    leaving_out: &[RunId],
) -> Result<ReadyAttempts, NotRead> {
    let now = compared(now);
    let kinds: Vec<_> = (kinds.iter())
        .filter(|kind| can_be_kept(&kind.0))
        .map(|kind| (kind.kind(), kind.version()))
        .collect();
    let left_out: Vec<&str> = (leaving_out.iter())
        .map(|run| run.0.as_str())
        .filter(|run| can_be_kept(run))
        .collect();
    let waiting = |when: &str, most: u8| Asked {
        text: format!(
            "SELECT ready_at, run, attempt FROM {attempts} \
             WHERE space = $1 AND handed_out_at IS NULL AND NOT ended AND attempt IS NOT NULL \
             AND ready_at {when} $2 AND (kind, version) IN (SELECT * FROM unnest($3, $4)) \
             AND run <> ALL ($5) ORDER BY ready_at, key LIMIT $6",
            attempts = names.attempts,
        ),
        values: vec![
            Value::text(space.as_str()),
            Value::text(&now),
            Value::Texts(kinds.iter().map(|(kind, _)| kind.0.as_str()).collect()),
            Value::Texts(
                kinds
                    .iter()
                    .map(|(_, version)| version.0.as_str())
                    .collect(),
            ),
            Value::Texts(left_out.clone()),
            Value::Whole(i64::from(most)),
        ],
    };
    let [ready, next] = read(gate, [waiting("<=", at_most.jobs()), waiting(">", 1)]).await?;
    let attempts = ready.iter().map(|row| {
        Ok(ReadyAttempt {
            run: RunId(held(row.try_get(1))?),
            attempt: attempt_of(held(row.try_get(2))?)?,
        })
    });
    Ok(ReadyAttempts {
        attempts: attempts.collect::<Result<_, NotRead>>()?,
        next: next_of(&next)?,
    })
}

/// Returns the attempt `key` of `space` as the store holds it, or none where it holds no attempt of that key: one statement.
pub(super) async fn attempt(
    gate: &Gate,
    names: &Names,
    space: &Space,
    key: &AttemptKey,
) -> Result<Option<KeptAttempt>, NotRead> {
    let asked = Asked {
        text: format!(
            "SELECT run, handed_out_at, ended, attempt FROM {attempts} \
             WHERE space = $1 AND key = ANY ($2)",
            attempts = names.attempts,
        ),
        values: vec![Value::text(space.as_str()), one_of(&key.0)],
    };
    let [rows] = read(gate, [asked]).await?;
    (rows.first())
        .map(|row| {
            let handed_out_at: Option<&str> = held(row.try_get(1))?;
            let text: Option<&str> = held(row.try_get(3))?;
            Ok(KeptAttempt {
                run: RunId(held(row.try_get(0))?),
                handed_out_at: handed_out_at.map(unserved::instant_of).transpose()?,
                ended: held(row.try_get(2))?,
                attempt: text.map(attempt_of).transpose()?,
            })
        })
        .transpose()
}

/// Returns the list of keys by which a statement looks for the row of `key`, an attempt's or a timer's: of that key, or of none where no row can hold it, so that such a key is one that is not kept, and what the statement is asked beside it is answered all the same.
pub(super) fn one_of(key: &str) -> Value<'_> {
    Value::Texts((can_be_kept(key).then_some(key)).into_iter().collect())
}

/// Returns what asks how far `run` came, whose answer [`progress`] reads.
pub(super) fn coming<'r>(names: &Names, run: Run<'r>) -> Asked<'r> {
    run.asked(
        format!(
            "SELECT taken, given FROM {progress} WHERE space = $1 AND run = $2",
            progress = names.progress,
        ),
        [],
    )
}

/// Returns how far a run came, from the answer of [`coming`]: as its start left it where the table holds no row of it.
pub(super) fn progress(rows: &[Row]) -> Result<Progress, NotRead> {
    rows.first().map_or(Ok(Progress::AT_START), came_to)
}

/// Returns how far a run came, from a row whose first two columns are the numbers taken and given.
fn came_to(row: &Row) -> Result<Progress, NotRead> {
    Progress::written(held(row.try_get(0))?, held(row.try_get(1))?).ok_or(NotRead::Unreadable)
}

/// Returns the first limit that `row` holds, its word and its instant at the two places given.
pub(super) fn first_limit(row: &Row, (limit, at): (usize, usize)) -> Result<FirstLimit, NotRead> {
    FirstLimit::written(held(row.try_get(limit))?, held(row.try_get(at))?)
        .ok_or(NotRead::Unreadable)
}

/// Returns the instant that `row` holds at `place`, written as a statement compares it.
fn at_of(row: &Row, place: usize) -> Result<Instant, NotRead> {
    instant_of(held(row.try_get(place))?).ok_or(NotRead::Unreadable)
}

/// Returns the instant of the next, from the answer of a statement that asks for the first after another, or none where none was found.
fn next_of(rows: &[Row]) -> Result<Option<Instant>, NotRead> {
    rows.first().map(|row| at_of(row, 0)).transpose()
}

/// Returns the attempt that `text` writes, or [`NotRead::Unreadable`] where it is not one as the format writes it.
pub(super) fn attempt_of(text: &str) -> Result<Attempt, NotRead> {
    nesting::read_json(text.as_bytes()).map_err(|_| NotRead::Unreadable)
}
