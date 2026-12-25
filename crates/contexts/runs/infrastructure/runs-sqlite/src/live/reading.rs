// SPDX-License-Identifier: Apache-2.0
//! What the module reads: the live runs, a run's occurrences, the timers whose instant came, the attempts that a worker may be handed, the attempts whose first limit came, and one attempt, each row read as the port's type, or answered as [`NotRead::Unreadable`] where what the database holds cannot be read back as it was kept.

use std::collections::BTreeMap;
use std::num::NonZeroU64;

use access::Space;
use graphs::{KindAndVersion, KindName, KindVersion};
use kept_live_runs::{
    FirstLimit, KeptAttempt, KeptLimit, KeptTimer, Limits, LiveRun, Occurrences, ReadyAttempt,
    ReadyAttempts, Recorded, Timers,
};
use kept_runs::NotRead;
use runs::{Attempt, AttemptKey, Instant, MaxJobs, Occurrence, RunId, TimerKey};
use serde_json::{Deserializer, Value};
use sqlite::{Connection, OptionalExtension, Transaction, params, read};

use super::instants::{compared, instant_of};
use super::limits::limit_of;
use super::writing::progress;
use crate::store::{self, failed};

/// Returns each live run of the store, in every space, in the order of their spaces and then of their ids, with the digest of its revision and the number of the last occurrence taken: one transaction of two statements, the store's live runs and every run's progress.
pub(super) fn live(connection: &mut Connection) -> Result<Vec<LiveRun>, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let runs = store::live_runs(&reading)?;
    let mut statement = reading
        .prepare("SELECT space, run, taken FROM runs_progress")
        .map_err(|error| failed(&error))?;
    let taken: BTreeMap<(String, String), i64> = statement
        .query_map([], |row| Ok(((row.get(0)?, row.get(1)?), row.get(2)?)))
        .map_err(|error| failed(&error))?
        .collect::<Result<_, _>>()
        .map_err(|error| failed(&error))?;
    (runs.into_iter())
        .map(|(space, run, revision)| {
            let taken = taken
                .get(&(space.as_str().to_owned(), run.0.clone()))
                .map_or(Ok(0), |taken| u64::try_from(*taken))
                .map_err(|_| NotRead::Unreadable)?;
            Ok(LiveRun {
                space,
                run,
                revision,
                taken: NonZeroU64::new(taken),
            })
        })
        .collect()
}

/// Returns the occurrences of the live run `run` of `space`, from the start's `started`, in the order of their numbers, with the number of the last taken; none where no live run of that id is kept there: one transaction of the run's digest and ended mark, its first occurrence, its later ones and its progress.
pub(super) fn occurrences(
    connection: &mut Connection,
    space: &Space,
    run: &RunId,
) -> Result<Occurrences, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    if !matches!(store::run_of(&reading, space, run)?, Some((_, false))) {
        return Ok(Occurrences::default());
    }
    let (started, at) =
        store::first_occurrence(&reading, space, run)?.ok_or(NotRead::Unreadable)?;
    let mut recorded = vec![Recorded {
        number: NonZeroU64::MIN,
        at,
        occurrence: started,
    }];
    let mut statement = reading
        .prepare(
            "SELECT number, at, occurrence FROM runs_occurrences \
             WHERE space = ?1 AND run = ?2 ORDER BY number",
        )
        .map_err(|error| failed(&error))?;
    let rows = statement
        .query_map(params![space.as_str(), run.0], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| failed(&error))?;
    for row in rows {
        let (number, at, occurrence) = row.map_err(|error| failed(&error))?;
        recorded.push(Recorded {
            number: (u64::try_from(number).ok())
                .and_then(NonZeroU64::new)
                .ok_or(NotRead::Unreadable)?,
            at: at.parse().map_err(|_| NotRead::Unreadable)?,
            occurrence: store::read_text(&occurrence, Deserializer::into_iter::<Occurrence>)
                .ok_or(NotRead::Unreadable)?,
        });
    }
    let (taken, _) = progress(&reading, space, run)?;
    Ok(Occurrences {
        taken: NonZeroU64::new(taken),
        recorded,
    })
}

/// Returns each timer of the store whose instant came at or before `until`, in the order of their instants and then of their keys, and the instant of the first after it: one transaction of two statements over `runs_timers_in_order`.
pub(super) fn timers(connection: &mut Connection, until: Instant) -> Result<Timers, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let until = compared(until);
    let mut statement = reading
        .prepare(
            "SELECT space, run, key, at FROM runs_timers WHERE at <= ?1 \
             ORDER BY at, key, space, run",
        )
        .map_err(|error| failed(&error))?;
    let came = statement
        .query_map([&until], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| failed(&error))?
        .map(|row| {
            let (space, run, key, at) = row.map_err(|error| failed(&error))?;
            Ok(KeptTimer {
                space: space.parse().map_err(|_| NotRead::Unreadable)?,
                run: RunId(run),
                key: TimerKey(key),
                at: instant_of(&at).ok_or(NotRead::Unreadable)?,
            })
        })
        .collect::<Result<Vec<_>, NotRead>>()?;
    let next: Option<String> = reading
        .query_row(
            "SELECT at FROM runs_timers WHERE at > ?1 ORDER BY at LIMIT 1",
            [&until],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    let next = next
        .map(|at| instant_of(&at).ok_or(NotRead::Unreadable))
        .transpose()?;
    Ok(Timers { came, next })
}

/// Returns each attempt of the store that has not ended, of a run that has not ended, whose first limit came at or before `until`, by the limit's instant, then the key, then the space, and the first such instant after it: one transaction of two statements over `runs_attempts_by_first_limit`.
pub(super) fn limits(connection: &mut Connection, until: Instant) -> Result<Limits, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let until = compared(until);
    let mut statement = reading
        .prepare(
            "SELECT space, run, key, first_limit, first_limit_at FROM runs_attempts \
             WHERE ended = 0 AND attempt IS NOT NULL AND first_limit_at <= ?1 \
             ORDER BY first_limit_at, key, space",
        )
        .map_err(|error| failed(&error))?;
    let passed = statement
        .query_map([&until], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|error| failed(&error))?
        .map(|row| {
            let (space, run, key, limit, at) = row.map_err(|error| failed(&error))?;
            Ok(KeptLimit {
                space: space.parse().map_err(|_| NotRead::Unreadable)?,
                run: RunId(run),
                key: AttemptKey(key),
                first: first_limit(&limit, &at)?,
            })
        })
        .collect::<Result<Vec<_>, NotRead>>()?;
    let next: Option<String> = reading
        .query_row(
            "SELECT first_limit_at FROM runs_attempts \
             WHERE ended = 0 AND attempt IS NOT NULL AND first_limit_at > ?1 \
             ORDER BY first_limit_at LIMIT 1",
            [&until],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    let next = next
        .map(|at| instant_of(&at).ok_or(NotRead::Unreadable))
        .transpose()?;
    Ok(Limits { passed, next })
}

/// Returns the first limit that `limit` and `at` write, as the table writes them, or [`NotRead::Unreadable`] where they write none.
pub(super) fn first_limit(limit: &str, at: &str) -> Result<FirstLimit, NotRead> {
    Ok(FirstLimit {
        limit: limit_of(limit).ok_or(NotRead::Unreadable)?,
        at: instant_of(at).ok_or(NotRead::Unreadable)?,
    })
}

/// Returns at most `at_most` attempts of live runs of `space` that are not among `leaving_out`, of a kind among `kinds`, neither handed out nor ended, whose ready instant came at or before `now`, by their ready instants and then their keys; and the earliest ready instant after `now` among such attempts of those kinds: one transaction of two statements over `runs_attempts_waiting`, each read row by row until it has what it needs.
///
/// Both statements leave out the runs of `leaving_out` by one bound value, the JSON list of their ids, which SQLite's `json_each` reads as a table: a statement binds one value however many runs are left out, so no count of them reaches the most values that SQLite binds to one statement.
pub(super) fn ready(
    connection: &mut Connection,
    space: &Space,
    kinds: &[KindAndVersion],
    (now, at_most): (Instant, MaxJobs),
    leaving_out: &[RunId],
) -> Result<ReadyAttempts, NotRead> {
    let reading = read(connection).map_err(|error| failed(&error))?;
    let now = compared(now);
    let left = Value::from(
        (leaving_out.iter())
            .map(|run| run.0.clone())
            .collect::<Vec<_>>(),
    );
    let left = left.to_string();
    let most = usize::from(at_most.jobs());
    let waiting =
        |when: &str, most: usize| waiting(&reading, (space, kinds, &left), (when, &now), most);
    let attempts = (waiting("ready_at <= ?2", most)?.into_iter())
        .map(|(run, _, text)| {
            Ok(ReadyAttempt {
                run: RunId(run),
                attempt: attempt_of(&text)?,
            })
        })
        .collect::<Result<Vec<_>, NotRead>>()?;
    let next = (waiting("ready_at > ?2", 1)?.into_iter())
        .next()
        .map(|(_, ready_at, _)| instant_of(&ready_at).ok_or(NotRead::Unreadable))
        .transpose()?;
    Ok(ReadyAttempts { attempts, next })
}

/// Returns the attempt `key` of `space` as the store holds it, or none where it holds no attempt of that key: one statement.
pub(super) fn attempt(
    connection: &Connection,
    space: &Space,
    key: &AttemptKey,
) -> Result<Option<KeptAttempt>, NotRead> {
    let row: Option<(String, Option<String>, i64, Option<String>)> = connection
        .query_row(
            "SELECT run, handed_out_at, ended, attempt FROM runs_attempts WHERE space = ?1 AND key = ?2",
            params![space.as_str(), key.0],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(|error| failed(&error))?;
    row.map(|(run, handed_out_at, ended, text)| {
        Ok(KeptAttempt {
            run: RunId(run),
            handed_out_at: (handed_out_at.as_deref())
                .map(str::parse)
                .transpose()
                .map_err(|_| NotRead::Unreadable)?,
            ended: store::ended_of(ended)?,
            attempt: text.as_deref().map(attempt_of).transpose()?,
        })
    })
    .transpose()
}

/// Returns the run, the ready instant as a statement compares it, and the text of at most `most` attempts of live runs of `space` that wait to be handed out, of a kind among `kinds`, of a run whose id is not in `left`, a JSON list of ids, whose ready instant meets `when`, the condition and the instant that it is compared with, by their ready instants and then their keys. The rows are read one at a time, and the reading stops once `most` are found.
fn waiting(
    reading: &Transaction<'_>,
    (space, kinds, left): (&Space, &[KindAndVersion], &str),
    (when, now): (&str, &str),
    most: usize,
) -> Result<Vec<(String, String, String)>, NotRead> {
    let mut statement = reading
        .prepare(&format!(
            "SELECT run, kind, version, ready_at, attempt FROM runs_attempts \
             WHERE space = ?1 AND handed_out_at IS NULL AND ended = 0 AND attempt IS NOT NULL \
             AND {when} AND run NOT IN (SELECT value FROM json_each(?3)) ORDER BY ready_at, key"
        ))
        .map_err(|error| failed(&error))?;
    let mut rows = statement
        .query(params![space.as_str(), now, left])
        .map_err(|error| failed(&error))?;
    let mut found = Vec::new();
    while found.len() < most {
        let Some(row) = rows.next().map_err(|error| failed(&error))? else {
            break;
        };
        let read = |column| row.get::<_, String>(column).map_err(|error| failed(&error));
        let kind = KindAndVersion::of(&KindName(read(1)?), &KindVersion(read(2)?));
        if kinds.contains(&kind) {
            found.push((read(0)?, read(3)?, read(4)?));
        }
    }
    Ok(found)
}

/// Returns the attempt that `text` writes, or [`NotRead::Unreadable`] where it is not one as the format writes it.
pub(super) fn attempt_of(text: &str) -> Result<Attempt, NotRead> {
    store::read_text(text, Deserializer::into_iter::<Attempt>).ok_or(NotRead::Unreadable)
}
