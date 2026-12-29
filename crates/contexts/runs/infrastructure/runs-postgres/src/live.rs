// SPDX-License-Identifier: Apache-2.0
//! The module of the live runs: every statement of the tables of the occurrences, the progress, the attempts and the timers, which hold what a live run goes on from. What the crate asks of them is their clearing as a run ends, which the store's one end of a run sends in the transaction that ends it.

use crate::asked::Asked;
use crate::moves::Names;
use crate::store::Run;

/// Returns what removes what `run` goes on from (local §5): its occurrences, its timers and its progress; and its attempts' texts, while each attempt's key and its marks stay. Four statements. It is called by the store's end of a run alone, so that every way a run ends clears it, and an attempt with no text is one of a run that ended.
pub(crate) fn cleared<'r>(names: &Names, run: Run<'r>) -> [Asked<'r>; 4] {
    [
        format!(
            "DELETE FROM {occurrences} WHERE space = $1 AND run = $2",
            occurrences = names.occurrences,
        ),
        format!(
            "DELETE FROM {timers} WHERE space = $1 AND run = $2",
            timers = names.timers,
        ),
        format!(
            "DELETE FROM {progress} WHERE space = $1 AND run = $2",
            progress = names.progress,
        ),
        format!(
            "UPDATE {attempts} SET attempt = NULL WHERE space = $1 AND run = $2",
            attempts = names.attempts,
        ),
    ]
    .map(|text| run.asked(text, []))
}
