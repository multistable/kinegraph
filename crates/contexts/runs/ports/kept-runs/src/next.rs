// SPDX-License-Identifier: Apache-2.0
//! A write of a live run's record that is the next after the record that it was made from, and names its run: what makes a write the next is checked here, once, where it is made, so a runner that writes it and an adapter that keeps it never hold the check again.

use std::num::NonZeroU64;

use runs::RunId;
use runs::record::{Record, RecordWrite};

/// A write of a live run's record that is the next after the record that it was made from (record §1, §7): it names the run of both records; its number is the record's and it holds no part, or its number is the record's plus one and it holds a part, and every part that it holds was changed at that number; and a write that ends the run holds a part, since a run's end changes its own fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextWrite {
    /// The run whose record it is.
    run: RunId,
    /// The number of the record that the write was made from.
    from: NonZeroU64,
    /// The write.
    record: RecordWrite,
}

impl NextWrite {
    /// Returns the write of `after` that is the next after `before`, the record that it was made from: each part of `after` changed after `before`'s number, as [`RecordWrite::of`] makes it; none where the two are records of two runs, or the write is not the next.
    #[must_use]
    pub fn after(before: &Record, after: &Record) -> Option<Self> {
        let from = before.number;
        let record = RecordWrite::of(after, Some(from));
        let unchanged = record.number == from && record.parts.is_empty();
        let next = from.checked_add(1).is_some_and(|next| {
            record.number == next
                && !record.parts.is_empty()
                && (record.parts.iter()).all(|part| part.changed == next)
        });
        let ends_whole = !record.ends || !record.parts.is_empty();
        let one_run = before.run.run == after.run.run;
        (one_run && (unchanged || next) && ends_whole).then(|| Self {
            run: after.run.run.clone(),
            from,
            record,
        })
    }

    /// Returns the run whose record it is.
    #[must_use]
    pub const fn run(&self) -> &RunId {
        &self.run
    }

    /// Returns the number of the record that the write was made from.
    #[must_use]
    pub const fn made_from(&self) -> NonZeroU64 {
        self.from
    }

    /// Returns the write.
    #[must_use]
    pub const fn record(&self) -> &RecordWrite {
        &self.record
    }
}
