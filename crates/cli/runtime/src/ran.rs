// SPDX-License-Identifier: Apache-2.0
//! What a leaf that ran says: the line of its result, the line of a refusal of its own, and, for a leaf that stays, its `ready` (command line §1, §2, §5).
//!
//! Each names the leaf as the line's `command` does, the program's name and the leaf's path. A result and a refusal carry the leaf's arguments as [`carried`] cuts them. A result is followed by no next action. A refusal of the leaf's own, of its settings, its store or where it listens, is followed by the description of the leaf, then by the program's: what to read before the invocation is given again.
//!
//! A refusal's line is no longer than its bound (command line §10 item 4). The texts that the caller gave are cut where its details are made, as [`cut()`](crate::cut()) cuts them, and `settings_refused`, whose list is the one that may be long, holds as many of its settings as fit, the first ones in their order, beside the count of them all.

use output::{
    Event, LeafDescription, LeafResult, Line, ProgramRefusal, Ran, Readied, Ready, Refused, Said,
    Unmade, Unwritten,
};
use serde_json::{Map, Value};

use crate::actions::{describe_leaf, describe_program};
use crate::cut::carried;
use crate::words;

/// Returns the line's `command` of `leaf`.
fn command(leaf: &LeafDescription) -> String {
    words::command(&leaf.leaf().path)
}

/// Returns the line of `result`, which `leaf` gave when it ran with `args`, followed by no next action.
///
/// # Errors
///
/// [`Unwritten::NotJson`] where the result cannot be written as JSON, which would be a fault of the program.
pub fn result_line<T: LeafResult>(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    result: &T,
) -> Result<Line, Unwritten> {
    let ran = Ran::of(carried(args), result)?;
    Ok(Line::of_result(command(leaf), ran, Vec::new()))
}

/// Returns the line of `refusal`, a refusal of `leaf`'s own when it ran with `args`, followed by the description of the leaf and then by the program's. Where `refusal` is `settings_refused` and its line would be past its bound, the line holds the first of its settings that fit, in their order, and its count stays the count of them all.
///
/// # Errors
///
/// [`Unmade`] where the line is not made, which it never is: its next actions are never empty.
pub fn refusal_line(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    refusal: &ProgramRefusal,
) -> Result<Line, Unmade> {
    let mut refusal = refusal.clone();
    loop {
        let said = Said::Refusal(Refused {
            args: Some(carried(args)),
            ..Refused::from(&refusal)
        });
        let next_actions = vec![describe_leaf(&leaf.leaf().path), describe_program()];
        let line = Line::new(command(leaf), said, next_actions)?;
        let past = matches!(line.text(), Err(Unwritten::PastBound { .. }));
        let ProgramRefusal::SettingsRefused(refused) = &mut refusal else {
            return Ok(line);
        };
        if !past || refused.settings.pop().is_none() {
            return Ok(line);
        }
    }
}

/// Returns the `ready` of `leaf`, a leaf that stays, with `readied`, what a caller needs to go on: it asked no server and no space, and its events hold no carried content.
#[must_use]
pub fn ready_event(leaf: &LeafDescription, readied: Readied) -> Event {
    Event::Ready(Ready {
        command: command(leaf),
        server: None,
        space: None,
        untrusted: false,
        readied,
    })
}
