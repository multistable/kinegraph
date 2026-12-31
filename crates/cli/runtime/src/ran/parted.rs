// SPDX-License-Identifier: Apache-2.0
//! The line of a result that is given in part where it does not fit whole, and that no next action asks the rest of: `convert`'s, whose rest is had with `--out` alone, since only the caller can name a file (converting §2).

use output::{LeafDescription, LeafResult, Line, NextAction, Ran, Unwritten};
use serde_json::{Map, Value};

use super::command;
use crate::given::carried;

/// Returns the line of `part(count)`, the whole of a result that holds `count` items, which `leaf`, a leaf that asks no server, gave when it ran with `args`, followed by `next_actions`; or, where that line would be past its bound or nest deeper than anything read, the line of `part(kept)` in its place, the result with its first `kept` items, as many as fit, with `result_cut`, followed by the same next actions. The most that fit is found by halving, since a part with more items takes more of the line.
///
/// # Errors
///
/// [`Unwritten::NotJson`] where a part cannot be written as JSON, which would be a fault of the program.
pub fn parted_line<T: LeafResult>(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    count: usize,
    part: impl Fn(usize) -> T,
    next_actions: &[NextAction],
) -> Result<Line, Unwritten> {
    let line = |kept: usize| {
        let ran = Ran {
            result_cut: kept < count,
            ..Ran::of(carried(args), &part(kept))?
        };
        Ok(Line::of_result(command(leaf), ran, next_actions.to_vec()))
    };
    let fits = |line: &Line| {
        !matches!(
            line.text(),
            Err(Unwritten::PastBound { .. } | Unwritten::TooDeep)
        )
    };
    let whole = line(count)?;
    if fits(&whole) {
        return Ok(whole);
    }
    let (mut fitting, mut too_many) = (0, count);
    while too_many - fitting > 1 {
        let middle = fitting + (too_many - fitting) / 2;
        if fits(&line(middle)?) {
            fitting = middle;
        } else {
            too_many = middle;
        }
    }
    line(fitting)
}
