// SPDX-License-Identifier: Apache-2.0
//! What the module reads: the run that a key names, a record whole or after a number, what a start was kept with, the starts of pending runs, and, for the module of the live runs, which run is live, its first occurrence and each live run. Each is one [`read`], whose statements go together, in one round trip, and which is ended before a row of it is judged; each row is read as the port's type, or answered as [`NotRead::Unreadable`] where it does not hold what was kept.

use std::num::NonZeroU64;

use access::Space;
use graphs::{Digest, WorkflowName};
use kept_runs::{KeptParts, NotRead, counted};
use kept_starts::{Pending, Written};
use postgres::Row;
use runs::record::{PartKind, PartText};
use runs::{Instant, Occurrence, RunId, StartKey, hashed};

use super::Run;
use crate::asked::{Asked, Value};
use crate::calls::read;
use crate::gate::Gate;
use crate::moves::Names;
use crate::unserved::{held, instant_of};

/// Returns the run that `key` names among the starts of `workflow` kept in `space`, or none.
pub(crate) async fn named(
    gate: &Gate,
    names: &Names,
    space: &Space,
    workflow: &WorkflowName,
    key: &StartKey,
) -> Result<Option<RunId>, NotRead> {
    let [rows] = read(gate, [naming(names, space, workflow, key)]).await?;
    run_named(&rows)
}

/// Returns what asks for the run that `key` names among the starts of `workflow` kept in `space`, whose answer [`run_named`] reads.
pub(super) fn naming<'v>(
    names: &Names,
    space: &'v Space,
    workflow: &'v WorkflowName,
    key: &StartKey,
) -> Asked<'v> {
    Asked {
        text: format!(
            "SELECT run FROM {keys} WHERE space = $1 AND workflow = $2 AND key_sha256 = $3",
            keys = names.keys,
        ),
        values: vec![
            Value::text(space.as_str()),
            Value::text(workflow.as_str()),
            Value::text(hashed(key.as_str())),
        ],
    }
}

/// Returns the run that a key names, or none where it names none, from the answer of [`naming`].
pub(super) fn run_named(rows: &[Row]) -> Result<Option<RunId>, NotRead> {
    (rows.first())
        .map(|row| held(row.try_get(0)).map(RunId))
        .transpose()
}

/// Returns the record of `run` in `space`, or none where no run of that id is kept there: its number, and each part changed after `after`, in the order of their kinds, then of their places, then of their names, each compared byte by byte.
///
/// A part whose `changed` is below 1, which no write makes, is read whatever `after` is, so that it is answered as [`NotRead::Unreadable`] and not left out; where `after` is not below the record's number, no part is.
pub(crate) async fn parts(
    gate: &Gate,
    names: &Names,
    space: &Space,
    run: &RunId,
    after: Option<NonZeroU64>,
) -> Result<Option<KeptParts>, NotRead> {
    let Some(of) = Run::of(space, run) else {
        return Ok(None);
    };
    let after = after.map_or(0, NonZeroU64::get);
    let numbered = of.asked(
        format!(
            "SELECT number FROM {records} WHERE space = $1 AND run = $2",
            records = names.records,
        ),
        [],
    );
    let changed = of.asked(
        format!(
            "SELECT kind, name, place, changed, text FROM {parts} \
             WHERE space = $1 AND run = $2 AND (changed > $3 OR changed < 1) \
             ORDER BY kind, place, name",
            parts = names.parts,
        ),
        [Value::Whole(i64::try_from(after).unwrap_or(i64::MAX))],
    );
    let [numbers, changed] = read(gate, [numbered, changed]).await?;
    let Some(number) = numbers.first() else {
        return Ok(None);
    };
    let number = counted(held(number.try_get(0))?)?;
    let changed = if after >= number.get() {
        &[]
    } else {
        changed.as_slice()
    };
    let parts = (changed.iter())
        .map(|row| {
            Ok(PartText {
                kind: PartKind::new(held(row.try_get(0))?),
                name: held(row.try_get(1))?,
                place: held(row.try_get(2))?,
                changed: counted(held(row.try_get(3))?)?,
                text: held(row.try_get(4))?,
            })
        })
        .collect::<Result<_, NotRead>>()?;
    Ok(Some(KeptParts { number, parts }))
}

/// Returns what the start of `run` in `space` was kept with: its `started`, the instant at which it was taken, and its revision's digest; none where no run of that id is kept there, or where it ended.
///
/// A live run whose first occurrence is not there, or is not a `started`, is [`NotRead::Unreadable`], since every start keeps one and only its run's end takes it away.
pub(crate) async fn start_written(
    gate: &Gate,
    names: &Names,
    space: &Space,
    run: &RunId,
) -> Result<Option<Written>, NotRead> {
    let Some(of) = Run::of(space, run) else {
        return Ok(None);
    };
    let [kept, first] = read(gate, [running(names, of), beginning(names, of)]).await?;
    let Some((revision, false)) = run_of(&kept)? else {
        return Ok(None);
    };
    let Some((Occurrence::Started(started), at)) = first_occurrence(&first)? else {
        return Err(NotRead::Unreadable);
    };
    Ok(Some(Written {
        started,
        at,
        revision,
    }))
}

/// Returns what asks which revision `run` runs and whether a write ended it, whose answer [`run_of`] reads.
pub(crate) fn running<'r>(names: &Names, run: Run<'r>) -> Asked<'r> {
    run.asked(
        format!(
            "SELECT digest, ended FROM {records} WHERE space = $1 AND run = $2",
            records = names.records,
        ),
        [],
    )
}

/// Returns the digest of the revision that a run runs, and whether a write ended it, or none where no such run is kept, from the answer of [`running`].
pub(crate) fn run_of(rows: &[Row]) -> Result<Option<(Digest, bool)>, NotRead> {
    (rows.first())
        .map(|row| {
            let digest: &str = held(row.try_get(0))?;
            let digest = digest.parse().map_err(|_| NotRead::Unreadable)?;
            Ok((digest, held(row.try_get(1))?))
        })
        .transpose()
}

/// Returns what asks for the first occurrence of `run`, whose answer [`first_occurrence`] reads.
pub(crate) fn beginning<'r>(names: &Names, run: Run<'r>) -> Asked<'r> {
    run.asked(
        format!(
            "SELECT started, at FROM {started} WHERE space = $1 AND run = $2",
            started = names.started,
        ),
        [],
    )
}

/// Returns a run's first occurrence, the `started` that its start was judged to, and the instant at which the start was taken, or none where no such run is kept or it ended, which took them away, from the answer of [`beginning`].
pub(crate) fn first_occurrence(rows: &[Row]) -> Result<Option<(Occurrence, Instant)>, NotRead> {
    (rows.first())
        .map(|row| {
            let started: &str = held(row.try_get(0))?;
            let started =
                nesting::read_json(started.as_bytes()).map_err(|_| NotRead::Unreadable)?;
            Ok((started, instant_of(held(row.try_get(1))?)?))
        })
        .transpose()
}

/// Returns what asks for each run that has not ended, in every space, in the order of their spaces and then of their ids, each compared byte by byte, whose answer [`live_runs`] reads.
pub(crate) fn living(names: &Names) -> Asked<'static> {
    Asked {
        text: format!(
            "SELECT space, run, digest FROM {records} WHERE NOT ended ORDER BY space, run",
            records = names.records,
        ),
        values: Vec::new(),
    }
}

/// Returns each run that has not ended, with the digest of the revision that it runs, a run whose record is `pending` among them (local §6), from the answer of [`living`].
pub(crate) fn live_runs(rows: &[Row]) -> Result<Vec<(Space, RunId, Digest)>, NotRead> {
    (rows.iter())
        .map(|row| {
            let (space, digest): (&str, &str) = (held(row.try_get(0))?, held(row.try_get(2))?);
            Ok((
                space.parse().map_err(|_| NotRead::Unreadable)?,
                RunId(held(row.try_get(1))?),
                digest.parse().map_err(|_| NotRead::Unreadable)?,
            ))
        })
        .collect()
}

/// Returns each start, of every space, whose run's record is numbered 1, in the order of [`Pending::order`].
///
/// The statement reads the table of the starts, which holds a row for each run that has not ended and no other, each with its record by its key. It reads each start whose record is not there or is numbered 1 or below, so that a start with no record, or with a number that no write makes, is answered as [`NotRead::Unreadable`] and not left out; the one number it reads that counts is 1. An instant is kept as the format writes it, which is not of one width, so its text does not compare as the instant does: the rows are read whole and sorted by their instants here.
pub(crate) async fn pending_starts(gate: &Gate, names: &Names) -> Result<Vec<Pending>, NotRead> {
    let text = format!(
        "SELECT space, run, started.at, kept.number \
         FROM {started} AS started LEFT JOIN {records} AS kept USING (space, run) \
         WHERE kept.number IS NULL OR kept.number <= 1",
        started = names.started,
        records = names.records,
    );
    let values = Vec::new();
    let [rows] = read(gate, [Asked { text, values }]).await?;
    let mut pending = (rows.iter())
        .map(|row| {
            let space: &str = held(row.try_get(0))?;
            let number: Option<i64> = held(row.try_get(3))?;
            counted(number.ok_or(NotRead::Unreadable)?)?;
            Ok(Pending {
                space: space.parse().map_err(|_| NotRead::Unreadable)?,
                run: RunId(held(row.try_get(1))?),
                at: instant_of(held(row.try_get(2))?)?,
            })
        })
        .collect::<Result<Vec<Pending>, NotRead>>()?;
    pending.sort_by(|one, other| one.order().cmp(&other.order()));
    Ok(pending)
}

/// Returns what asks whether a run is kept, ended or not: one row, a truth. It names the table of the records, which is there only where runs' first move was made.
pub(crate) fn keeps_a_run(names: &Names) -> String {
    format!(
        "SELECT EXISTS (SELECT FROM {records})",
        records = names.records
    )
}
