// SPDX-License-Identifier: Apache-2.0
//! The places of the requests that a server holds open: at most as many at once as its user says, each held by a [`HeldOpen`] and given back when that is dropped.
//!
//! What a request that finds no place free is answered, and which requests take one, is its user's to say.

use std::sync::atomic::{AtomicUsize, Ordering};

/// The places of the requests that a server holds open, at most as many at once as it was made with.
#[derive(Debug)]
pub struct Holds {
    /// The most places held at once.
    most: usize,
    /// How many are held now.
    held: AtomicUsize,
}

/// One place among [`Holds`], held until it is dropped.
#[derive(Debug)]
pub struct HeldOpen<'h> {
    /// The places that it is one of.
    holds: &'h Holds,
}

impl Holds {
    /// Returns places of which at most `most` are held at once, none of them held.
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

    /// Returns a place, held until it is dropped, or none where as many are held as there may be. Two callers at once never hold more than that between them.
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
    /// Gives the place back.
    fn drop(&mut self) {
        self.holds.held.fetch_sub(1, Ordering::AcqRel);
    }
}
