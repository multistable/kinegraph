// SPDX-License-Identifier: Apache-2.0
//! How many requests a server holds open: at most as many at once as its user says, each counted by a [`HeldOpen`] until that is dropped.
//!
//! Which requests are counted, and what one is answered that would be counted past as many as there may be, is its user's to say.

use std::sync::atomic::{AtomicUsize, Ordering};

/// How many requests a server holds open: at most as many at once as it was made with, each counted by a [`HeldOpen`] until that is dropped.
#[derive(Debug)]
pub struct Holds {
    /// The most requests held open at once.
    most: usize,
    /// How many are held open now.
    held: AtomicUsize,
}

/// One request counted among [`Holds`] as held open, until it is dropped.
#[derive(Debug)]
pub struct HeldOpen<'h> {
    /// What counts it.
    holds: &'h Holds,
}

impl Holds {
    /// Returns the count of requests held open, of which there may be at most `most` at once, with none counted.
    ///
    /// # Examples
    ///
    /// ```
    /// use kinegraph_listen::Holds;
    ///
    /// let holds = Holds::new(1);
    /// let held = holds.hold();
    /// assert!(held.is_some());
    /// assert!(holds.hold().is_none());
    /// drop(held);
    /// assert!(holds.hold().is_some());
    /// ```
    #[must_use]
    pub const fn new(most: usize) -> Self {
        Self {
            most,
            held: AtomicUsize::new(0),
        }
    }

    /// Counts one more request held open, and returns what counts it until it is dropped; none where as many are held open as there may be. Two callers at once never count more than that between them.
    #[must_use]
    pub fn hold(&self) -> Option<HeldOpen<'_>> {
        (self.held)
            .try_update(Ordering::AcqRel, Ordering::Acquire, |held| {
                (held < self.most).then_some(held + 1)
            })
            .ok()
            .map(|_| HeldOpen { holds: self })
    }
}

impl Drop for HeldOpen<'_> {
    /// Counts the request no more.
    fn drop(&mut self) {
        self.holds.held.fetch_sub(1, Ordering::AcqRel);
    }
}
