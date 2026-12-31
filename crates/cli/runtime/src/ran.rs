// SPDX-License-Identifier: Apache-2.0
//! What a leaf that ran says: the line of its result, the line of a refusal of its own, and, for a leaf that stays, its `ready` (command line §1, §2, §5); and, for a leaf that asks a server, the lines of what it passed through from the server's reply, of the file that `--out` wrote, and of a refusal, the program's or the server's problem carried whole, each with the server and the space that it asked (command line §6, §10).
//!
//! Each names the leaf as the line's `command` does, the program's name and the leaf's path. A result and a refusal carry the leaf's arguments as [`carried`] cuts them. A result is followed by the next actions that the leaf gives, none where it gives none. A refusal of the leaf's own, such as one of `check`, `test`, `init` or a leaf of `kinds`, or of its settings, its store or where it listens, is followed by the description of the leaf, then by the program's: what to read before the invocation is given again; and a refusal of its words that a leaf that asks a server judges itself, `invalid_argument` or `unknown_option`, by its first example before them, as the reader's refusal of them is (command line §5).
//!
//! A result that a leaf passed through is untrusted where the leaf's description says so (command line §11). Where its line would be past its bound, or nest deeper than anything read, the leaf's cut of it, what fits a line, stands in its place, with `result_cut`, so that a line is always made, followed by the leaf's next actions, then by the description of the leaf, then by the program's, which say how to have it whole (command line §10 item 5). A server's problem whose details would take its line past its bound keeps the first of its details, in their order, as many as fit whole, and, where the first that does not fit whole is a list of which an item fits, that list's first items, as many as fit, with `details_cut` and no count beside the list (command line §10 item 4).
//!
//! A refusal's line is no longer than its bound (command line §10 item 4). The texts that the caller gave are cut where its details are made, as [`cut()`](crate::cut()) cuts them, and `settings_refused`, `document_refused`, `scenario_refused` and `not_passed`, whose lists are those that may be long, hold their first settings, findings or scenarios, in their order, as many as fit, beside the counts of them all; `lock_stale` its first kinds of each of its three lists, which share the line's room in their order, `added`, `changed` and `removed`, beside the count of each; and `manifests_not_given` the last lines of its `said`, as many as fit, beside `said_count` (project §7). An entry of `test`'s two refusals that would take the line deeper than anything read, judged where it stands in the line, is as one that does not fit: the list stops before it (command line §10 item 7).
//!
//! A leaf that asks no server and gives a page of a list says it by [`page_line`], with as many of the page's items as fit its line and the next actions that the leaf gives for them, and one whose result may be past its line by [`kept_line`], with its cut in its place where it is, with `result_cut` (command line §10 item 5), or, where the leaf's own next actions follow it either way, by [`parted_line`], with as many of its items as fit.

mod parted;

use output::{
    DocumentRefused, Event, LeafDescription, LeafError, LeafResult, Line, LineReason, LockStale,
    ManifestsNotGiven, NextAction, NotPassed, Out, ProgramReason, ProgramRefusal, Ran, Readied,
    Ready, Refused, Said, ScenarioRefused, ServerAsked, SettingsRefused, SpaceAsked, Unmade,
    Unwritten, written_bytes,
};
use serde_json::{Map, Value};

use crate::actions::{describe_leaf, describe_program, first_example, once};
use crate::fit::{first_fitting, last_fitting};
use crate::given::carried;
use crate::words;

pub use parted::parted_line;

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
    result_line_then(leaf, args, result, Vec::new())
}

/// Returns the line of `result`, which `leaf` gave when it ran with `args`, followed by `next_actions`.
///
/// # Errors
///
/// [`Unwritten::NotJson`] where the result cannot be written as JSON, which would be a fault of the program.
pub fn result_line_then<T: LeafResult>(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    result: &T,
    next_actions: Vec<NextAction>,
) -> Result<Line, Unwritten> {
    let ran = Ran::of(carried(args), result)?;
    Ok(Line::of_result(command(leaf), ran, next_actions))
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
            let of = |scenarios| {
                ProgramRefusal::ScenarioRefused(ScenarioRefused {
                    count: refused.count,
                    scenarios,
                })
            };
            scenarios_fitted(leaf, args, &refused.scenarios, written_bytes, of)
        }
        ProgramRefusal::NotPassed(refused) => {
            let of = |scenarios| {
                ProgramRefusal::NotPassed(NotPassed {
                    passed: refused.passed,
                    not_passed: refused.not_passed,
                    scenarios,
                })
            };
            scenarios_fitted(leaf, args, &refused.scenarios, written_bytes, of)
        }
        ProgramRefusal::ManifestsNotGiven(refused) => said_fitted(leaf, args, refused),
        ProgramRefusal::LockStale(refused) => stale_fitted(leaf, args, refused),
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
        | ProgramRefusal::RunnerRefused(_)
        | ProgramRefusal::ServerUnreachable(_)
        | ProgramRefusal::ServerUnverified(_)
        | ProgramRefusal::LeafTimedOut(_)
        | ProgramRefusal::NotReady(_)
        | ProgramRefusal::UnchangedRetry(_)
        | ProgramRefusal::ReplyUnread(_)
        | ProgramRefusal::WriteRefused(_)
        | ProgramRefusal::PathTaken(_)
        | ProgramRefusal::ProjectRefused(_)
        | ProgramRefusal::NoKind(_)
        | ProgramRefusal::NotConverted(_) => made(leaf, args, refusal),
    }
}

/// Returns the line of `refused`, a `manifests_not_given` of `leaf`'s own when it ran with `args`, that holds the last lines of its `said`, in their order, as many as fit within its bound; `said_count` stays the count of them all (project §7).
fn said_fitted(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    refused: &ManifestsNotGiven,
) -> Result<Line, Unmade> {
    let said = refused.said.as_deref().unwrap_or_default();
    let with = |kept: usize| {
        let last = said
            .get(said.len().saturating_sub(kept)..)
            .unwrap_or_default();
        ProgramRefusal::ManifestsNotGiven(Box::new(ManifestsNotGiven {
            said: refused.said.as_ref().map(|_| last.to_vec()),
            ..refused.clone()
        }))
    };
    let bare = written(&made(leaf, args, &with(0))?);
    let sizes = said
        .iter()
        .map(|line| written_bytes(line).unwrap_or(usize::MAX));
    let kept = last_fitting(sizes, Line::REFUSAL_BYTES.saturating_sub(bare));
    made(leaf, args, &with(kept))
}

/// Returns the line of `refused`, a `lock_stale` of `leaf`'s own when it ran with `args`, whose three lists hold their first kinds, as many as fit within its bound, the room taken in their order: `added` first, then `changed` in what it leaves, then `removed`; the three counts stay those of them all (project §7).
fn stale_fitted(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    refused: &LockStale,
) -> Result<Line, Unmade> {
    let lists = [&refused.added, &refused.changed, &refused.removed];
    let mut kept = [0; 3];
    let with = |kept: [usize; 3]| {
        let [added, changed, removed] =
            [0, 1, 2].map(|list| match (lists.get(list), kept.get(list)) {
                (Some(items), Some(&kept)) => items.iter().take(kept).cloned().collect(),
                (Some(_) | None, _) => Vec::new(),
            });
        ProgramRefusal::LockStale(Box::new(LockStale {
            added,
            changed,
            removed,
            ..refused.clone()
        }))
    };
    for (list, items) in lists.iter().enumerate() {
        let bare = written(&made(leaf, args, &with(kept))?);
        let sizes = items
            .iter()
            .map(|kind| written_bytes(kind).unwrap_or(usize::MAX));
        if let Some(place) = kept.get_mut(list) {
            *place = first_fitting(sizes, Line::REFUSAL_BYTES.saturating_sub(bare));
        }
    }
    made(leaf, args, &with(kept))
}

/// Returns the line of the page that `page` gives of as many of its first `count` items as fit within a result's bound, which `leaf`, a leaf that asks no server, gave when it ran with `args`, followed by the next actions that `page` gives with it: of all `count` where they fit, and otherwise of the most that fit, found by taking one item fewer at a time, so that the leaf's `next` and its next action say where the page stopped (command line §10 item 5). Where not even one item fits, the page holds none: `page` gives it, and the line of it, whatever it holds.
///
/// # Errors
///
/// [`Unwritten::NotJson`] where a page cannot be written as JSON, which would be a fault of the program; and what the line of no item meets, where even it is not written.
pub fn page_line<T: LeafResult>(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    count: usize,
    page: impl Fn(usize) -> (T, Vec<NextAction>),
) -> Result<Line, Unwritten> {
    for kept in (1..=count).rev() {
        let (result, next_actions) = page(kept);
        let line = Line::of_result(
            command(leaf),
            Ran::of(carried(args), &result)?,
            next_actions,
        );
        if line.text().is_ok() {
            return Ok(line);
        }
    }
    let (result, next_actions) = page(0);
    Ok(Line::of_result(
        command(leaf),
        Ran::of(carried(args), &result)?,
        next_actions,
    ))
}

/// Returns the line of `whole`, which `leaf`, a leaf that asks no server, gave when it ran with `args`, followed by no next action; or, where that line would be past its bound or nest deeper than anything read, the line of `cut`, what fits a line, in its place, with `result_cut`, followed by the description of the leaf and then by the program's, which say how to have it whole (command line §10 item 5).
///
/// # Errors
///
/// [`Unwritten::NotJson`] where a result cannot be written as JSON, which would be a fault of the program.
pub fn kept_line<T: LeafResult, C: LeafResult>(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    whole: &T,
    cut: impl FnOnce() -> C,
) -> Result<Line, Unwritten> {
    let line = Line::of_result(command(leaf), Ran::of(carried(args), whole)?, Vec::new());
    if !matches!(
        line.text(),
        Err(Unwritten::PastBound { .. } | Unwritten::TooDeep)
    ) {
        return Ok(line);
    }
    let ran = Ran {
        result_cut: true,
        ..Ran::of(carried(args), &cut())?
    };
    let described = vec![describe_leaf(&leaf.leaf().path), describe_program()];
    Ok(Line::of_result(command(leaf), ran, described))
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

/// Returns the line of `of(kept)`, a refusal of `test`'s own when `leaf` ran with `args`, whose list holds the first of `scenarios`, in their order, as many as fit within its bound, where `bytes` gives what each takes: as [`fitted`] makes it, but that a scenario whose line would nest deeper than anything read (command line §10 item 7), where it stands, is as one that does not fit, so that the list stops before it. A scenario stands at one depth wherever it stands in its list, so the line of the refusal whose list holds it alone judges it where it stands.
///
/// Of the four lists that a refusal fits, those of `test`'s two refusals are judged so. An entry of `not_passed` holds its differences, whose `expected` is a value of the scenario's and may nest as deep as a file may, and stands several levels further down in the line; an entry of `scenario_refused` holds no such value, and is judged as the other refusal's entries are. A setting and a finding hold texts, words and pointers alone.
fn scenarios_fitted<T: Clone>(
    leaf: &LeafDescription,
    args: &Map<String, Value>,
    scenarios: &[T],
    bytes: impl Fn(&T) -> Result<usize, Unwritten>,
    of: impl Fn(Vec<T>) -> ProgramRefusal,
) -> Result<Line, Unmade> {
    let sizes = scenarios.iter().map(|scenario| {
        let alone = made(leaf, args, &of(vec![scenario.clone()]));
        let within = alone.is_ok_and(|line| !matches!(line.text(), Err(Unwritten::TooDeep)));
        bytes(scenario)
            .ok()
            .filter(|_| within)
            .unwrap_or(usize::MAX)
    });
    fitted(leaf, args, sizes, |kept| {
        of(scenarios.iter().take(kept).cloned().collect())
    })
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

/// Returns the line of `refused`, a refusal that `leaf`, a leaf that asks a server, met when it ran with `args`, where it read them, at `place`: the program's own, or a server's problem carried whole. It is followed by the description of the leaf and then by the program's, and, where it refuses the leaf's words, `invalid_argument` or `unknown_option`, by the leaf's first example before them, as the reader's refusal of them is. A problem's details that would take the line past its bound are cut to the first of them that fit whole, in their order, with `details_cut`; where the first member that does not fit whole is a list, its first items that fit beside them are kept with it, and it is left out where none fits, and nothing after it is kept (command line §10 item 4).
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
    let mut members = refused.error.details.into_iter();
    bare.error.details = members.by_ref().take(kept).collect();
    if let Some((key, Value::Array(items))) = members.next() {
        let mut opened = bare.clone();
        opened
            .error
            .details
            .insert(key.clone(), Value::Array(Vec::new()));
        let room = Line::REFUSAL_BYTES.saturating_sub(written(&line(&opened)?));
        let taken = items
            .iter()
            .map(|item| written_bytes(item).unwrap_or(usize::MAX));
        let fitting = first_fitting(taken, room);
        if fitting > 0 {
            let first = items.into_iter().take(fitting).collect();
            bare.error.details.insert(key, Value::Array(first));
        }
    }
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

/// Returns the `ready` of `leaf`, a leaf that stays, with `readied`, what a caller needs to go on: it asked no server and no space, and it holds `untrusted` where the leaf's description states it (command line §11).
#[must_use]
pub fn ready_event(leaf: &LeafDescription, readied: Readied) -> Event {
    Event::Ready(Ready {
        command: command(leaf),
        server: None,
        space: None,
        untrusted: leaf.leaf().untrusted,
        readied,
    })
}
