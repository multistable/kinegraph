// SPDX-License-Identifier: Apache-2.0
//! The `take`s that the task holds while no attempt may be handed them (local §4, API §6), and what makes each ask again.

use access::Space;
use runs::Instant;

use crate::handle::Taking;
use crate::task::{Task, Work, earliest};

/// A `take` that waits for an attempt.
pub(crate) struct HeldTake {
    /// The `take`.
    pub(crate) taking: Taking,
    /// The instant at which its wait is up.
    pub(crate) until: Instant,
    /// The earliest instant after its last ask at which an attempt of its kinds may start, none where none waits.
    pub(crate) next: Option<Instant>,
    /// Whether a step of its space opened an attempt since its last ask.
    pub(crate) opened: bool,
}

impl HeldTake {
    /// Returns whether the `take` asks again at `now`: a step of its space opened an attempt, an attempt of its kinds may start, or its wait is up.
    fn due(&self, now: Instant) -> bool {
        self.opened || self.until <= now || self.next.is_some_and(|next| next <= now)
    }
}

impl<S, D, C> Task<S, D, C> {
    /// Marks each held `take` of `space` as one that asks again, since a step there opened an attempt.
    pub(crate) fn opened(&mut self, space: &Space) {
        for held in &mut self.held {
            if held.taking.space == *space {
                held.opened = true;
            }
        }
    }

    /// Puts each held `take` that asks again at `now` back in the queue, with the end of its wait, and drops each whose worker no longer waits; returns whether any was put back.
    pub(crate) fn held_due(&mut self, now: Instant) -> bool {
        let (due, held): (Vec<HeldTake>, Vec<HeldTake>) = std::mem::take(&mut self.held)
            .into_iter()
            .filter(|held| !held.taking.reply.is_closed())
            .partition(|held| held.due(now));
        self.held = held;
        let any = !due.is_empty();
        for held in due {
            self.work
                .push_back(Work::Take(held.taking, Some(held.until)));
        }
        any
    }

    /// Returns the earliest instant at which a held `take` whose worker still waits asks again of itself: its wait is up, or an attempt of its kinds may start.
    pub(crate) fn held_wake(&self) -> Option<Instant> {
        (self.held.iter())
            .filter(|held| !held.taking.reply.is_closed())
            .fold(None, |wake, held| {
                earliest(earliest(wake, Some(held.until)), held.next)
            })
    }
}
