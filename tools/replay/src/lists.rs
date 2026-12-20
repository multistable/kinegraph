// SPDX-License-Identifier: Apache-2.0
//! The lists beside the vectors that say what the cases came to: `passed.txt` and `differences.toml`.

use std::collections::BTreeMap;

use crate::compare::Verdict;
use crate::folder::Recorded;

pub(crate) mod differences;
pub(crate) mod passed;

/// Each case with what it came to, by its id.
pub(crate) type ById<'a> = BTreeMap<&'a str, (&'a Recorded, &'a Verdict)>;

/// Returns each of `judged` by its id.
pub(crate) fn by_id(judged: &[(Recorded, Verdict)]) -> ById<'_> {
    judged
        .iter()
        .map(|(recorded, verdict)| (recorded.case.id.as_str(), (recorded, verdict)))
        .collect()
}

/// Returns the line, from 1, that holds the byte `offset` of `text`.
fn line_at(text: &str, offset: usize) -> usize {
    text.get(..offset)
        .unwrap_or(text)
        .bytes()
        .filter(|byte| *byte == b'\n')
        .count()
        + 1
}
