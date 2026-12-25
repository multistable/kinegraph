// SPDX-License-Identifier: Apache-2.0
//! How `runs_attempts` writes the limit that an attempt passes first: one word for each case of [`Limit`], which its `CHECK` admits alone, and reads each back by the cases in turn.

use kept_live_runs::Limit;

/// Returns the word that the table writes for `limit`.
pub(super) const fn word(limit: Limit) -> &'static str {
    match limit {
        Limit::Wait => "wait",
        Limit::Lost => "lost",
        Limit::Deadline => "deadline",
    }
}

/// Returns the limit that `written` writes, or none where it writes none: of the cases of [`Limit`], in turn from the first, the one whose word it is.
pub(super) fn limit_of(written: &str) -> Option<Limit> {
    std::iter::successors(Some(Limit::Wait), |limit| after(*limit))
        .find(|limit| word(*limit) == written)
}

/// Returns the case of [`Limit`] after `limit`, in the order of their declaration, none after the last; so a case added to `Limit` stops the build here as in [`word`], until it is read back too.
const fn after(limit: Limit) -> Option<Limit> {
    match limit {
        Limit::Wait => Some(Limit::Lost),
        Limit::Lost => Some(Limit::Deadline),
        Limit::Deadline => None,
    }
}

#[cfg(test)]
mod tests {
    use kept_live_runs::Limit;

    use super::{limit_of, word};

    /// Each limit's word reads back as that limit, and a text that is no limit's word reads as none.
    ///
    /// Scenario: the words of the wait, the 90 seconds and the deadline, and `Lost` and an empty text, each read back.
    ///
    /// Expected behavior:
    /// - each word reads back as its limit;
    /// - `Lost` and the empty text read as none.
    #[test]
    fn each_limit_s_word_reads_back_as_that_limit() {
        let limits = [Limit::Wait, Limit::Lost, Limit::Deadline];
        assert_eq!(limits.map(|limit| limit_of(word(limit))), limits.map(Some));
        assert_eq!([limit_of("Lost"), limit_of("")], [None, None]);
    }
}
