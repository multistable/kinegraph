// SPDX-License-Identifier: Apache-2.0
//! The lists beside the vectors: `passed.txt` and `differences.toml`, which say what the cases came to, and `closed.toml`, which says what holds each closed row of the recorded lists.

use std::collections::BTreeMap;

use crate::compare::Verdict;
use crate::folder::Recorded;

pub(crate) mod closed;
pub(crate) mod differences;
pub(crate) mod passed;

/// The command that writes `passed.txt` and the tables of the recorded lists.
pub(crate) const WRITE: &str = "cargo run --package replay -- write conformance";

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
