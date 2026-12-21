// SPDX-License-Identifier: Apache-2.0
//! An adapter of the port that answers with what it was given, and counts how often it is asked. It stands once, here, and the tests of the port's callers include it by its path, naming the port's crate `kinegraph_deployed_spaces` and access's `kinegraph_access`.

use std::collections::BTreeSet;
use std::future::{Future, ready};
use std::sync::atomic::{AtomicUsize, Ordering};

use kinegraph_access::Space;
use kinegraph_deployed_spaces::{DeployedSpaces, Unavailable};

/// An adapter that answers with what it was given, and counts how often it is asked.
pub(crate) struct Answering {
    /// What it answers.
    answer: Result<BTreeSet<Space>, Unavailable>,
    /// How often it was asked.
    pub(crate) asked: AtomicUsize,
}

impl Answering {
    /// Returns an adapter that answers `answer`, and has not been asked.
    pub(crate) const fn new(answer: Result<BTreeSet<Space>, Unavailable>) -> Self {
        Self {
            answer,
            asked: AtomicUsize::new(0),
        }
    }
}

impl DeployedSpaces for Answering {
    fn spaces(&self) -> impl Future<Output = Result<BTreeSet<Space>, Unavailable>> + Send {
        self.asked.fetch_add(1, Ordering::Relaxed);
        ready(self.answer.clone())
    }
}
