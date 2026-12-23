// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal owes the machine, and the order in which it is due (scenario §4).

use std::collections::BTreeMap;

use runs::{Instant, Occurrence};

/// What is owed, each by the instant at which it is due and the order in which it was owed: what is due soonest goes first, and of two that are due at one instant, the one that was owed first (scenario §4).
#[derive(Debug, Default)]
pub(super) struct Due {
    /// Each occurrence that is owed, by its instant and the number of its owing, counted from 0.
    owed: BTreeMap<(Instant, u64), Occurrence>,
    /// How many occurrences were owed, so that the next owed comes after each before it.
    count: u64,
}

impl Due {
    /// Owes `occurrence`, due at `at`, after everything owed before it.
    pub(super) fn owe(&mut self, at: Instant, occurrence: Occurrence) {
        self.owed.insert((at, self.count), occurrence);
        self.count = self.count.saturating_add(1);
    }

    /// Takes what is due soonest, with its instant, or nothing where nothing is owed.
    pub(super) fn next(&mut self) -> Option<(Instant, Occurrence)> {
        self.owed
            .pop_first()
            .map(|((at, _), occurrence)| (at, occurrence))
    }
}
