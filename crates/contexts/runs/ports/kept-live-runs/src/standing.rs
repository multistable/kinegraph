// SPDX-License-Identifier: Apache-2.0
//! What an adapter judges a write of a live run by, as it reads it back of its rows: how far the run came, [`Progress`], and what is marked of an attempt, [`Marks`]. An adapter keeps the numbers and the marks as its store writes them, and what each says of a write is worked out here alone.

use std::num::NonZeroU64;

/// How far a live run came: the number of the last of its occurrences that was taken, and of the last that was given a number (local §2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// The number of the last that was taken, 0 where none was.
    taken: u64,
    /// The number of the last that was given one, from 1, the start's `started`.
    given: NonZeroU64,
}

impl Progress {
    /// How far a run came as its start left it: none taken, and only the start's `started` given a number.
    pub const AT_START: Self = Self {
        taken: 0,
        given: NonZeroU64::MIN,
    };

    /// Returns the progress that a store writes as `taken` and `given`, or none where they write none: a `taken` below 0, a `given` below 1, or a `taken` past the `given`.
    #[must_use]
    pub fn written(taken: i64, given: i64) -> Option<Self> {
        let taken = u64::try_from(taken).ok()?;
        let given = u64::try_from(given).ok().and_then(NonZeroU64::new)?;
        (taken <= given.get()).then_some(Self { taken, given })
    }

    /// Returns the number of the last occurrence that was taken, none where none was.
    #[must_use]
    pub const fn taken(self) -> Option<NonZeroU64> {
        NonZeroU64::new(self.taken)
    }

    /// Returns the number of the last occurrence that was given one.
    #[must_use]
    pub const fn given(self) -> NonZeroU64 {
        self.given
    }

    /// Returns the number of the next occurrence that is recorded: the last that was given, plus one.
    #[must_use]
    pub const fn next(self) -> NonZeroU64 {
        self.given.saturating_add(1)
    }

    /// Whether a step may take the occurrence numbered `number`: it is the one after the last that was taken, and it is recorded.
    #[must_use]
    pub const fn takes(self, number: NonZeroU64) -> bool {
        number.get() == self.taken.saturating_add(1) && number.get() <= self.given.get()
    }
}

/// What is marked of an attempt beside its text, which stays once its run has ended (local §5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Marks {
    /// Whether it was handed out.
    pub handed_out: bool,
    /// Whether it ended.
    pub ended: bool,
}

impl Marks {
    /// Whether the attempt waits to be handed out: it was not, and it has not ended (worker §4).
    #[must_use]
    pub const fn waits(self) -> bool {
        !self.handed_out && !self.ended
    }
}
