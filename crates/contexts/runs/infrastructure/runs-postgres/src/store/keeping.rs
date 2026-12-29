// SPDX-License-Identifier: Apache-2.0
//! What the module writes: a start, and a write of a record, each whole, in one transaction. One that judges what stands takes two calls of it: the first takes the row on which every other write of the same start's key, or of the same run, waits, and reads; the second writes and commits.

use std::num::NonZeroU64;

use access::Space;
use kept_runs::{Keep, KeptStart, NotKept, NotRead};
use postgres::{Fault, Pool, Row, Transaction};
use runs::record::{PartText, RecordWrite};
use runs::{Occurrence, RunId, StartKey, hashed};

use super::reading::{counted, naming, run_named};
use super::{Run, run_ended};
use crate::asked::{Asked, Value, parameters, statements};
use crate::moves::Names;
use crate::unserved::{held, not_kept, unserved};

/// Keeps `start` in `space`, all of it or none of it, or answers the run that its key names.
///
/// The key is kept first, before the run that it names, and its reference to that run is checked as the transaction commits: so a start whose key names a run is answered with it, though its own run's id be kept already, and one whose run's id alone is kept already is refused by the records' key, which is unavailable. Where nothing is to be kept, the transaction is rolled back, and what the rollback meets changes nothing of the answer: a transaction that is not committed keeps nothing.
pub(crate) async fn start(
    pool: &Pool,
    names: &Names,
    space: &Space,
    start: &KeptStart,
) -> Result<Keep, NotKept> {
    let writing = pool.take().await.map_err(failed)?.write();
    let (writing, before) = match &start.key {
        Some(key) => (by_key(writing, names, space, start, key).await).map_err(failed)?,
        None => (writing, Ok(None)),
    };
    let kept = match before {
        Ok(None) => started(names, space, start),
        Ok(Some(run)) => {
            drop(writing.rollback().await);
            return Ok(Keep::Named(run));
        }
        Err(not_read) => Err(not_read),
    };
    match kept {
        Ok(asked) => committed(writing, &asked).await.map(|()| Keep::Kept),
        Err(not_read) => {
            drop(writing.rollback().await);
            Err(not_kept(not_read))
        }
    }
}

/// Keeps `key` of `start` in `writing` where it names no run of the start's workflow in `space`, and reads the run that it names, in one call; returns the transaction, with none where the key is kept for this start, or with the run that it named before.
///
/// The key's row is written only where the table holds none of it: where another transaction has written it and not ended, the statement waits for that one's end, and writes the row where that one was rolled back, and none where it was committed. The read after it begins once it has ended, so it sees the row that kept it from being written. A key that was not written and names no run, as where another tool takes the row away between the two, is unavailable.
async fn by_key(
    writing: Transaction,
    names: &Names,
    space: &Space,
    start: &KeptStart,
    key: &StartKey,
) -> Result<(Transaction, Result<Option<RunId>, NotRead>), Fault> {
    let keeping = Asked {
        text: format!(
            "INSERT INTO {keys} (space, workflow, key_sha256, run) VALUES ($1, $2, $3, $4) \
             ON CONFLICT (space, workflow, key_sha256) DO NOTHING RETURNING run",
            keys = names.keys,
        ),
        values: vec![
            Value::text(space.as_str()),
            Value::text(start.workflow.as_str()),
            Value::text(hashed(key.as_str())),
            Value::text(&start.started.run.0),
        ],
    };
    let asked = [keeping, naming(names, space, &start.workflow, key)];
    let parameters = parameters(&asked);
    let (writing, answers) = writing.send(&statements(&asked, &parameters)).await?;
    let mut answers = answers.into_iter();
    let written = answers.next().unwrap_or_default();
    let before = if written.is_empty() {
        run_named(&answers.next().unwrap_or_default())
            .and_then(|run| run.map(Some).ok_or(NotRead::Unavailable))
    } else {
        Ok(None)
    };
    Ok((writing, before))
}

/// Returns what keeps `start` in `space` beside its key: its run, its `started` with its instant, and its record's first write, with the run's end where that write ends it; or [`NotRead::Unavailable`] where a number of it is past 2⁶³ − 1, or its `started` cannot be written as text.
fn started<'s>(
    names: &Names,
    space: &'s Space,
    start: &'s KeptStart,
) -> Result<Vec<Asked<'s>>, NotRead> {
    let run = Run::of(space, &start.started.run);
    let text = serde_json::to_string(&Occurrence::Started(start.started.clone()))
        .map_err(|_| NotRead::Unavailable)?;
    let kept = run.asked(
        format!(
            "INSERT INTO {records} (space, run, digest, number, ended) \
             VALUES ($1, $2, $3, $4, false)",
            records = names.records,
        ),
        [
            Value::text(start.revision.as_str()),
            Value::Whole(whole(start.record.number)?),
        ],
    );
    let first = run.asked(
        format!(
            "INSERT INTO {started} (space, run, started, at) VALUES ($1, $2, $3, $4)",
            started = names.started,
        ),
        [Value::text(text), Value::text(start.at.to_string())],
    );
    let ended = start.record.ends.then(|| run_ended(names, run));
    Ok([kept, first, parts_kept(names, run, &start.record.parts)?]
        .into_iter()
        .chain(ended.into_iter().flatten())
        .collect())
}

/// Writes `write` of the record of `run` in `space`, all of it or none of it, where its number is greater than the record's, and else changes nothing, or answers why it is not kept.
///
/// The first call takes the lock of the run's row, on which another write of the run waits, or for which this one waits; the statement then reads the row as the other left it. So of two writes of one run at once, the second judges by the number and the ended mark that the first committed.
pub(crate) async fn write(
    pool: &Pool,
    names: &Names,
    space: &Space,
    run: &RunId,
    write: &RecordWrite,
) -> Result<(), NotKept> {
    let run = Run::of(space, run);
    let asked = [run.asked(
        format!(
            "SELECT number, ended FROM {records} WHERE space = $1 AND run = $2 FOR UPDATE",
            records = names.records,
        ),
        [],
    )];
    let parameters = parameters(&asked);
    let writing = pool.take().await.map_err(failed)?.write();
    let (writing, answers) =
        (writing.send(&statements(&asked, &parameters)).await).map_err(failed)?;
    let judged = match standing(answers.first().map_or(&[], Vec::as_slice)) {
        Err(not_read) => Err(Err(not_kept(not_read))),
        Ok(None) => Err(Err(NotKept::NoRun)),
        Ok(Some((number, _))) if write.number <= number => Err(Ok(())),
        Ok(Some((_, true))) => Err(Err(NotKept::Ended)),
        Ok(Some((_, false))) => {
            written(names, run, write).map_err(|not_read| Err(not_kept(not_read)))
        }
    };
    match judged {
        Ok(asked) => committed(writing, &asked).await,
        Err(answer) => {
            drop(writing.rollback().await);
            answer
        }
    }
}

/// Returns the number of a run's record, and whether a write ended the run, or none where no run was found, from the row that a write locks.
fn standing(rows: &[Row]) -> Result<Option<(NonZeroU64, bool)>, NotRead> {
    (rows.first())
        .map(|row| Ok((counted(held(row.try_get(0))?)?, held(row.try_get(1))?)))
        .transpose()
}

/// Returns what makes `write` of the record of `run`: its parts, its number, and the run's end where it ends it; or [`NotRead::Unavailable`] where a number of it is past 2⁶³ − 1.
fn written<'w>(
    names: &Names,
    run: Run<'w>,
    write: &'w RecordWrite,
) -> Result<Vec<Asked<'w>>, NotRead> {
    let numbered = run.asked(
        format!(
            "UPDATE {records} SET number = $3 WHERE space = $1 AND run = $2",
            records = names.records,
        ),
        [Value::Whole(whole(write.number)?)],
    );
    let ended = write.ends.then(|| run_ended(names, run));
    Ok([parts_kept(names, run, &write.parts)?, numbered]
        .into_iter()
        .chain(ended.into_iter().flatten())
        .collect())
}

/// Returns what keeps each of `parts` of the record of `run` where its `changed` is greater than the one held under its kind and its name, or where none is held, with its place and its text: one statement, given the lists of its columns; or [`NotRead::Unavailable`] where a part's `changed` is past 2⁶³ − 1.
fn parts_kept<'p>(
    names: &Names,
    run: Run<'p>,
    parts: &'p [PartText],
) -> Result<Asked<'p>, NotRead> {
    let changed = (parts.iter())
        .map(|part| whole(part.changed))
        .collect::<Result<_, _>>()?;
    let texts = |of: fn(&PartText) -> &str| Value::Texts(parts.iter().map(of).collect());
    Ok(run.asked(
        format!(
            "INSERT INTO {parts} AS held (space, run, kind, name, place, changed, text) \
             SELECT $1, $2, part.* FROM unnest($3, $4, $5, $6, $7) AS part \
             ON CONFLICT (space, run, kind, name) DO UPDATE SET \
             place = excluded.place, changed = excluded.changed, text = excluded.text \
             WHERE excluded.changed > held.changed",
            parts = names.parts,
        ),
        [
            texts(|part| part.kind.as_str()),
            texts(|part| &part.name),
            texts(|part| &part.place),
            Value::Wholes(changed),
            texts(|part| &part.text),
        ],
    ))
}

/// Sends `asked` in `writing` with its commit.
async fn committed(writing: Transaction, asked: &[Asked<'_>]) -> Result<(), NotKept> {
    let parameters = parameters(asked);
    (writing.commit(&statements(asked, &parameters)).await)
        .map(|_| ())
        .map_err(failed)
}

/// Returns why a start or a write that `fault` ended is not kept.
#[expect(
    clippy::needless_pass_by_value,
    reason = "each call hands it the fault that it takes from its own result"
)]
fn failed(fault: Fault) -> NotKept {
    not_kept(unserved(&fault))
}

/// Returns `number` as a `bigint` holds it, or [`NotRead::Unavailable`] where it is past 2⁶³ − 1, which none holds.
fn whole(number: NonZeroU64) -> Result<i64, NotRead> {
    i64::try_from(number.get()).map_err(|_| NotRead::Unavailable)
}
