// SPDX-License-Identifier: Apache-2.0
//! How `runs_attempts` writes the limit that an attempt passes first: one word for each case of [`Limit`], which its `CHECK` admits alone.

use kept_live_runs::Limit;

/// Returns the word that the table writes for `limit`.
pub(super) const fn word(limit: Limit) -> &'static str {
    match limit {
        Limit::Wait => "wait",
        Limit::Lost => "lost",
        Limit::Deadline => "deadline",
    }
}

/// Returns the limit that `written` writes, or none where it writes none.
pub(super) fn limit_of(written: &str) -> Option<Limit> {
    [Limit::Wait, Limit::Lost, Limit::Deadline]
        .into_iter()
        .find(|limit| word(*limit) == written)
}
