// SPDX-License-Identifier: Apache-2.0
//! A read: one place at which an expression reads from the value that it is evaluated
//! over. A read that stands within a path's brackets shares that path, which is held once,
//! so what the reads of a text hold grows as the text does.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use crate::path::Step;

/// One place at which an expression reads from the value that it is evaluated over: keys
/// and indexes read from the whole of the value, or from within each item that other keys
/// and indexes reach, as inside a step's brackets.
#[derive(Clone, Default)]
pub struct Read {
    /// What the read starts from.
    within: Within,
    /// The keys and indexes read from there, in order.
    steps: Arc<[Step]>,
}

/// What a read starts from: what the first `count` steps of `read` reach, or the whole of
/// the value where there is no `read`. The read is shared, and not copied.
#[derive(Debug, Clone, Default)]
pub(crate) struct Within {
    /// The read whose steps lead to it, where it is not the whole.
    read: Option<Arc<Read>>,
    /// How many of those steps lead to it.
    count: usize,
}

impl Read {
    /// Returns the read of `steps` from what `within` reaches from the whole of a value.
    #[must_use]
    pub fn new(within: Vec<Step>, steps: Vec<Step>) -> Self {
        let count = within.len();
        let read = (count > 0).then(|| {
            Arc::new(Self {
                within: Within::default(),
                steps: within.into(),
            })
        });
        Self {
            within: Within { read, count },
            steps: steps.into(),
        }
    }

    /// Returns the read of `steps` from `within`.
    pub(crate) fn at(within: Within, steps: Vec<Step>) -> Self {
        Self {
            within,
            steps: steps.into(),
        }
    }

    /// Returns the keys and indexes that lead from the whole of the value to what the read
    /// starts from, in order: each value that they reach, and each item of a list among
    /// those, as inside a step's brackets. None where it starts from the whole.
    pub fn within(&self) -> impl Iterator<Item = &Step> {
        let mut parts = Vec::new();
        let mut within = &self.within;
        while let Some(read) = &within.read {
            parts.push(read.steps.get(..within.count).unwrap_or_default());
            within = &read.within;
        }
        parts.into_iter().rev().flatten()
    }

    /// Returns the keys and indexes read from what the read starts from, in order: none
    /// where the read is of what it starts from, as `$` is.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
}

impl Within {
    /// Returns what the first `count` steps of `read` reach.
    pub(crate) fn part(read: &Arc<Read>, count: usize) -> Self {
        Self {
            read: Some(Arc::clone(read)),
            count,
        }
    }

    /// Returns what every step of `read` reaches.
    pub(crate) fn reached(read: &Read) -> Self {
        Self {
            read: Some(Arc::new(read.clone())),
            count: read.steps.len(),
        }
    }
}

impl PartialEq for Read {
    fn eq(&self, other: &Self) -> bool {
        self.within().eq(other.within()) && self.steps == other.steps
    }
}

impl Eq for Read {}

impl Hash for Read {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.within().collect::<Vec<_>>().hash(state);
        self.steps.hash(state);
    }
}

impl fmt::Debug for Read {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Read")
            .field("within", &self.within().collect::<Vec<_>>())
            .field("steps", &self.steps)
            .finish()
    }
}

/// What the reads of a text hold: each path once, however many reads stand within it.
#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::sync::Arc;

    use super::Read;
    use crate::{Bounds, Expression};

    /// The bounds that these checks hold a text to.
    const BOUNDS: Bounds = Bounds {
        characters: 8_192,
        depth: 64,
    };

    /// Returns how many steps `reads` hold, counting the steps of a read that others share
    /// once.
    fn held(reads: &[&Read]) -> usize {
        let mut seen = HashSet::new();
        let mut count = 0;
        for read in reads {
            let mut next = Some(*read);
            while let Some(read) = next {
                if seen.insert(Arc::as_ptr(&read.steps)) {
                    count += read.steps.len();
                }
                next = read.within.read.as_deref();
            }
        }
        count
    }

    /// A read within a path's brackets shares the path that it stands in, so that what the reads of a text hold grows as the text does, and not as its square, wherever the brackets stand.
    ///
    /// Scenario: `a.a.….a[b][b]…[b]`, a hundred keys and then a hundred filters, and `a[b].a[b]….a[b]`, a hundred keys each with a filter.
    ///
    /// Expected behavior:
    /// - the reads of each hold two hundred steps: the hundred keys once, and the one key of each filter.
    #[test]
    fn a_read_within_brackets_shares_the_path_that_it_stands_in() {
        let keys = vec!["a"; 100].join(".");
        let filters = "[b]".repeat(100);
        let each = vec!["a[b]"; 100].join(".");

        for text in [format!("{keys}{filters}"), each] {
            let expression = Expression::parse(&text, BOUNDS).unwrap();
            assert_eq!(held(&expression.reads()), 200, "{text}");
        }
    }
}
