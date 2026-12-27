// SPDX-License-Identifier: Apache-2.0
//! What a leaf that ran says: the line of its result, the line of a refusal of its own, and, for a leaf that stays, its `ready` (command line §1, §2, §5); and, for a leaf that asks a server, the lines of what it passed through from the server's reply, of the file that `--out` wrote, and of a refusal, the program's or the server's problem carried whole, each with the server and the space that it asked (command line §6, §10).
//!
//! Each names the leaf as the line's `command` does, the program's name and the leaf's path. A result and a refusal carry the leaf's arguments as [`carried`] cuts them. A result of a leaf that asks no server is followed by no next action, and one of a leaf that asks a server by those that the leaf gives. A refusal of the leaf's own, of its settings, its store or where it listens, is followed by the description of the leaf, then by the program's: what to read before the invocation is given again; and a refusal of its words that a leaf that asks a server judges itself, `invalid_argument` or `unknown_option`, by its first example before them, as the reader's refusal of them is (command line §5).
//!
//! A result that a leaf passed through is untrusted where the leaf's description says so (command line §11). Where its line would be past its bound, or nest deeper than anything read, the leaf's cut of it, what fits a line, stands in its place, with `result_cut`, so that a line is always made, followed by the leaf's next actions, then by the description of the leaf, then by the program's, which say how to have it whole (command line §10 item 5). A server's problem whose details would take its line past its bound keeps the first of its details, in their order, as many as fit, with `details_cut` (command line §10 item 4).
//!
//! A refusal's line is no longer than its bound (command line §10 item 4). The texts that the caller gave are cut where its details are made, as [`cut()`](crate::cut()) cuts them, and `settings_refused`, `document_refused`, `scenario_refused` and `not_passed`, whose lists are those that may be long, hold their first settings, findings or scenarios, in their order, as many as fit, beside the counts of them all. An entry of `test`'s two refusals that would take the line deeper than anything read, judged where it stands in the line, is as one that does not fit: the list stops before it (command line §10 item 7).

use output::{
    DocumentRefused, Event, LeafDescription, LeafError, LeafResult, Line, LineReason, NextAction,
    NotPassed, NotPassedScenario, Out, ProgramReason, ProgramRefusal, Ran, Readied, Ready, Refused,
    RefusedScenario, Said, ScenarioRefused, ServerAsked, SettingsRefused, SpaceAsked, Unmade,
    Unwritten, written_bytes,
};
use serde_json::{Map, Value};

use crate::actions::{describe_leaf, describe_program, first_example, once};
use crate::fit::first_fitting;
use crate::given::carried;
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

/// Returns the line of `refusal`, a refusal of `leaf`'s own when it ran with `args`, followed by the description of the leaf and then by the program's. Where `refusal` is `settings_refused`, `document_refused`, `scenario_refused` or `not_passed`, the line holds the first of its settings, its findings or its scenarios, in their order, as many as fit within its bound, and its counts stay those of them all (command line §10 item 4); of `scenario_refused` and `not_passed`, a scenario that would take the line deeper than anything read does not fit (item 7).
///
/// # Errors
///
/// [`Unmade`] where the line is not made, which it never is: its next actions are never empty.
pub fn refusal_line(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    refusal: &ProgramRefusal,
) -> Result<Line, Unmade> {
    match refusal {
        ProgramRefusal::SettingsRefused(refused) => {
            let sizes = (refused.settings.iter())
                .map(|setting| written_bytes(setting).unwrap_or(usize::MAX));
            fitted(leaf, args, sizes, |kept| {
                ProgramRefusal::SettingsRefused(SettingsRefused {
                    count: refused.count,
                    settings: refused.settings.iter().take(kept).cloned().collect(),
                })
            })
        }
        ProgramRefusal::DocumentRefused(refused) => {
            let sizes = (refused.findings.iter())
                .map(|finding| written_bytes(finding).unwrap_or(usize::MAX));
            fitted(leaf, args, sizes, |kept| {
                ProgramRefusal::DocumentRefused(DocumentRefused {
                    count: refused.count,
                    findings: refused.findings.iter().take(kept).cloned().collect(),
                })
            })
        }
        ProgramRefusal::ScenarioRefused(refused) => {
            let of = |scenarios: Vec<RefusedScenario>| {
                ProgramRefusal::ScenarioRefused(ScenarioRefused {
                    count: refused.count,
                    scenarios,
                })
            };
            let sizes = (refused.scenarios.iter()).map(|scenario| {
                standing(
                    leaf,
                    args,
                    written_bytes(scenario),
                    &of(vec![scenario.clone()]),
                )
            });
            fitted(leaf, args, sizes, |kept| {
                of(refused.scenarios.iter().take(kept).cloned().collect())
            })
        }
        ProgramRefusal::NotPassed(refused) => {
            let of = |scenarios: Vec<NotPassedScenario>| {
                ProgramRefusal::NotPassed(NotPassed {
                    passed: refused.passed,
                    not_passed: refused.not_passed,
                    scenarios,
                })
            };
            let sizes = (refused.scenarios.iter()).map(|scenario| {
                standing(
                    leaf,
                    args,
                    written_bytes(scenario),
                    &of(vec![scenario.clone()]),
                )
            });
            fitted(leaf, args, sizes, |kept| {
                of(refused.scenarios.iter().take(kept).cloned().collect())
            })
        }
        ProgramRefusal::InvalidWord(_)
        | ProgramRefusal::UnknownLeaf(_)
        | ProgramRefusal::UnknownOption(_)
        | ProgramRefusal::InvalidVariable(_)
        | ProgramRefusal::InvalidArgument(_)
        | ProgramRefusal::Unconfirmed(_)
        | ProgramRefusal::NoSpace
        | ProgramRefusal::CredentialUnusable(_)
        | ProgramRefusal::NoFile(_)
        | ProgramRefusal::ReadRefused(_)
        | ProgramRefusal::FileUnreadable(_)
        | ProgramRefusal::StoreRefused(_)
        | ProgramRefusal::StoreUnreachable(_)
        | ProgramRefusal::ListenRefused(_)
        | ProgramRefusal::ServerUnreachable(_)
        | ProgramRefusal::ServerUnverified(_)
        | ProgramRefusal::LeafTimedOut(_)
        | ProgramRefusal::NotReady(_)
        | ProgramRefusal::UnchangedRetry(_)
        | ProgramRefusal::ReplyUnread(_)
        | ProgramRefusal::WriteRefused(_) => made(leaf, args, refusal),
    }
}

/// Returns the line of `refusal(kept)`, a refusal of `leaf`'s own when it ran with `args`, that holds the first `kept` items of its list, as many as fit within its bound, where `sizes` are the bytes that each item takes, in their order.
fn fitted(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    sizes: impl Iterator<Item = usize>,
    refusal: impl Fn(usize) -> ProgramRefusal,
) -> Result<Line, Unmade> {
    let bare = written(&made(leaf, args, &refusal(0))?);
    let kept = first_fitting(sizes, Line::REFUSAL_BYTES.saturating_sub(bare));
    made(leaf, args, &refusal(kept))
}

/// Returns `bytes`, what an entry of a scenario takes in its list, where they were counted and `alone`, the refusal whose list holds that entry alone, makes a line of `leaf`'s, run with `args`, that nests no deeper than anything read (command line §10 item 7); and otherwise the most that a `usize` holds, so that the list stops before the entry as before one that does not fit. An entry stands at one depth wherever it stands in its list, so the line of it alone judges it where it stands.
///
/// Of the four lists that a refusal fits, those of `test`'s two refusals are judged so. An entry of `not_passed` holds its differences, whose `expected` is a value of the scenario's and may nest as deep as a file may, and stands several levels further down in the line; an entry of `scenario_refused` holds no such value, and is judged as the other refusal's entries are. A setting and a finding hold texts, words and pointers alone.
fn standing(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    bytes: Result<usize, Unwritten>,
    alone: &ProgramRefusal,
) -> usize {
    let within =
        made(leaf, args, alone).is_ok_and(|line| !matches!(line.text(), Err(Unwritten::TooDeep)));
    bytes.ok().filter(|_| within).unwrap_or(usize::MAX)
}

/// Returns the line of `refusal`, a refusal of `leaf`'s own when it ran with `args`, whole.
fn made(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    refusal: &ProgramRefusal,
) -> Result<Line, Unmade> {
    let said = Said::Refusal(Refused {
        args: Some(carried(args)),
        ..Refused::from(refusal)
    });
    let next_actions = vec![describe_leaf(&leaf.leaf().path), describe_program()];
    Line::new(command(leaf), said, next_actions)
}

/// Where a leaf that asks a server asked: the server, where it was told one that it could ask, and the space, where it asked about one (command line §2, §6).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// The server that the leaf asked, or tried to.
    pub server: Option<ServerAsked>,
    /// The space that the leaf asked about, or tried to.
    pub space: Option<SpaceAsked>,
}

impl Place {
    /// Returns `line` with the server and the space of the place, where it has them.
    fn on(&self, line: Line) -> Line {
        let line = match &self.server {
            Some(server) => line.with_server(server.clone()),
            None => line,
        };
        match &self.space {
            Some(space) => line.with_space(space.clone()),
            None => line,
        }
    }
}

/// Returns the line of `result`, which `leaf`, a leaf that asks a server, passed through from the server's reply when it ran with `args` at `place`, followed by `next_actions`; or, where that line would be past its bound or nest deeper than anything read (command line §10 items 4, 7), the line of `cut(&result)`, the result cut to what fits a line, in its place, with `result_cut`, followed by `next_actions`, then by the description of the leaf and then by the program's. Each is untrusted where the leaf's description says so.
#[must_use]
pub fn passed_line(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    place: &Place,
    result: &Value,
    cut: impl FnOnce(&Value) -> Value,
    next_actions: Vec<NextAction>,
) -> Line {
    let untrusted = leaf.leaf().untrusted;
    let ran = |result, result_cut| Ran {
        args: carried(args),
        result,
        result_cut,
        untrusted,
    };
    let whole = place.on(Line::of_result(
        command(leaf),
        ran(result.clone(), false),
        next_actions.clone(),
    ));
    if !matches!(
        whole.text(),
        Err(Unwritten::PastBound { .. } | Unwritten::TooDeep)
    ) {
        return whole;
    }
    let described = [describe_leaf(&leaf.leaf().path), describe_program()];
    place.on(Line::of_result(
        command(leaf),
        ran(cut(result), true),
        once(next_actions.into_iter().chain(described)),
    ))
}

/// Returns the line of `out`, the file that holds the whole result that `leaf`, a leaf that asks a server, gave when it ran with `args` at `place`, followed by `next_actions`, and untrusted where the leaf's description says so (command line §10 item 5).
///
/// # Errors
///
/// [`Unwritten::NotJson`] where the file's description cannot be written as JSON, which it always can.
pub fn out_line(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    place: &Place,
    out: &Out,
    next_actions: Vec<NextAction>,
) -> Result<Line, Unwritten> {
    let ran = Ran {
        untrusted: leaf.leaf().untrusted,
        ..Ran::out(carried(args), out)?
    };
    Ok(place.on(Line::of_result(command(leaf), ran, next_actions)))
}

/// Returns the line of `refused`, a refusal that `leaf`, a leaf that asks a server, met when it ran with `args`, where it read them, at `place`: the program's own, or a server's problem carried whole. It is followed by the description of the leaf and then by the program's, and, where it refuses the leaf's words, `invalid_argument` or `unknown_option`, by the leaf's first example before them, as the reader's refusal of them is. A problem's details that would take the line past its bound are cut to the first of them that fit, in their order, with `details_cut`.
///
/// # Errors
///
/// [`Unmade`] where the line is not made, which it never is: its next actions are never empty.
pub fn refused_line(
    leaf: &LeafDescription,
    args: Option<&Map<String, Value>>,
    place: &Place,
    refused: Refused,
) -> Result<Line, Unmade> {
    let path = &leaf.leaf().path;
    let of_words = matches!(
        refused.error.reason(),
        LineReason::Known(LeafError::Program(
            ProgramReason::InvalidArgument | ProgramReason::UnknownOption
        ))
    );
    let example = first_example(leaf).filter(|_| of_words);
    let next_actions = once(
        example
            .into_iter()
            .chain([describe_leaf(path), describe_program()]),
    );
    let refused = Refused {
        args: args.map(carried),
        ..refused
    };
    let line = |refused: &Refused| {
        Line::new(
            command(leaf),
            Said::Refusal(refused.clone()),
            next_actions.clone(),
        )
        .map(|line| place.on(line))
    };
    let whole = line(&refused)?;
    if !matches!(whole.text(), Err(Unwritten::PastBound { .. })) {
        return Ok(whole);
    }
    let mut bare = refused.clone();
    bare.error.details = Map::new();
    bare.error.details_cut = true;
    let room = Line::REFUSAL_BYTES.saturating_sub(written(&line(&bare)?));
    let taken = (refused.error.details.iter()).map(|(key, value)| {
        let member = Map::from_iter([(key.clone(), value.clone())]);
        written_bytes(&member).map_or(usize::MAX, |bytes| bytes.saturating_sub(2))
    });
    let kept = first_fitting(taken, room);
    bare.error.details = refused.error.details.into_iter().take(kept).collect();
    line(&bare)
}

/// Returns how many bytes `line` takes as it is printed, its line feed among them, whether it is within its bound or past it; or the most that a `usize` holds where it cannot be written as JSON or nests too deep.
fn written(line: &Line) -> usize {
    match line.text() {
        Ok(text) => text.len(),
        Err(Unwritten::PastBound { bytes, bound: _ }) => bytes,
        Err(Unwritten::NotJson | Unwritten::TooDeep) => usize::MAX,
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
