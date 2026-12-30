// SPDX-License-Identifier: Apache-2.0
//! The store's module: every statement of the tables of the records, the keys, the starts' `started` and the parts, and the calls over them of the port that keeps the runs and of the port that reads back the starts that were written.
//!
//! [`run_ended`] is the one end of a run: its ended mark and the removal of its `started`, with what the module of the live runs clears (local §5). Every way a run ends in the crate passes through it, and it makes the one call from this module into the other: a run's end touches the tables of both.
//!
//! What the module of the live runs asks of these tables, in its own transactions, is a statement that this module gives beside what reads its answer: [`locking`] with [`standing`], [`next_written`], [`running`] with [`run_of`], [`beginning`] with [`first_occurrence`], and [`living`] with [`live_runs`].
//!
//! A `started` holds values that may nest as deep as a value may (bounds §1), with its own object above them, so it is read by `nesting::read_json`; a text that nests deeper, or holds more than one value, is unreadable.

mod keeping;
mod reading;

use access::Space;
use runs::RunId;

use crate::asked::{Asked, Value, can_be_kept};
use crate::live::cleared;
use crate::moves::Names;

pub(crate) use self::keeping::{locking, next_written, standing, start, write};
pub(crate) use self::reading::{
    beginning, first_occurrence, keeps_a_run, live_runs, living, named, parts, pending_starts,
    run_of, running, start_written,
};

/// A run of a space, by which each of its rows is found: the first two values of a statement of them.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Run<'r> {
    /// The space.
    space: &'r str,
    /// The run's id.
    run: &'r str,
}

impl<'r> Run<'r> {
    /// Returns the run `run` of `space`, or none where its id is one that no row can hold ([`can_be_kept`]): such a run is not kept, so a call that names one answers so with no statement asked, and a start of one is not kept.
    pub(crate) fn of(space: &'r Space, run: &'r RunId) -> Option<Self> {
        can_be_kept(&run.0).then(|| Self {
            space: space.as_str(),
            run: &run.0,
        })
    }

    /// Returns `text` as a statement whose values are the space, the run and then `columns`.
    pub(crate) fn asked(
        self,
        text: String,
        columns: impl IntoIterator<Item = Value<'r>>,
    ) -> Asked<'r> {
        Asked {
            text,
            values: [Value::text(self.space), Value::text(self.run)]
                .into_iter()
                .chain(columns)
                .collect(),
        }
    }
}

/// Returns what marks `run` ended, and takes away its start's `started` with the instant of its start and what the run goes on from ([`cleared`]), so that nothing of that outlives the run (local §5, record §5): six statements. The start's key stays, and so do its attempts' keys and marks.
pub(crate) fn run_ended<'r>(names: &Names, run: Run<'r>) -> impl Iterator<Item = Asked<'r>> {
    let marked = format!(
        "UPDATE {records} SET ended = true WHERE space = $1 AND run = $2",
        records = names.records,
    );
    let removed = format!(
        "DELETE FROM {started} WHERE space = $1 AND run = $2",
        started = names.started,
    );
    [marked, removed]
        .map(|text| run.asked(text, []))
        .into_iter()
        .chain(cleared(names, run))
}
