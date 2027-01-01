// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal owes the machine, and the order in which it is due (scenario §4).

use std::collections::BTreeMap;

use runs::{Instant, Occurrence, duration_of};

/// Returns the instant at which what a scenario says to come `after_seconds` after `from` is due; where it says no seconds, `from` itself (scenario §2, §3, §4). Seconds below 0, which the scenario's schema refuses, would add nothing.
pub(super) fn due_at(from: Instant, after_seconds: Option<f64>) -> Instant {
    from.later_by(duration_of(after_seconds.unwrap_or_default()).unwrap_or_default())
}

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

    /// Takes what is due soonest, or nothing where nothing is owed.
    pub(super) fn next(&mut self) -> Option<NextDue> {
        (self.owed.pop_first()).map(|((at, number), occurrence)| NextDue {
            number,
            at,
            occurrence,
        })
    }

    /// Takes the arrival that is due soonest, or nothing where none is owed, and takes out what is due before it: what a step called for, which a run that has ended does not wait for (scenario §6).
    pub(super) fn next_arrival(&mut self) -> Option<NextDue> {
        loop {
            let owed = self.next()?;
            match &owed.occurrence {
                Occurrence::Message(_) => return Some(owed),
                Occurrence::Started(_)
                | Occurrence::AttemptSettled {
                    key: _,
                    settlement: _,
                }
                | Occurrence::TimerFired { key: _ }
                | Occurrence::Emitted(_) => {}
            }
        }
    }
}

/// What is owed, as the rehearsal gives it to the machine.
#[derive(Debug)]
pub(super) struct NextDue {
    /// The number of its owing, counted from 0.
    pub(super) number: u64,
    /// The instant at which it is due.
    pub(super) at: Instant,
    /// The occurrence.
    pub(super) occurrence: Occurrence,
}
