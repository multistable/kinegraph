// SPDX-License-Identifier: Apache-2.0
//! Whether this engine answers a case as it was recorded: its answer and the recorded one, each settled (`settle.rs`), are the same line, and say the same of what JSON cannot say, a refusal's wording aside. So a number keeps its text, `1` is not `1.0`, and the order of an object's keys counts.

use std::collections::BTreeMap;

use crate::case::{Case, Kind};
use crate::json::{Json, below};
use crate::line::line;
use crate::settle::{self, Settled};
use crate::slots::Slots;

/// How many characters of a value a finding shows.
const SHOWN: usize = 160;

/// What a case comes to.
pub(crate) enum Verdict {
    /// Its slot is not filled.
    Open,
    /// This engine answers it as recorded.
    Equal,
    /// This engine answers it otherwise, first at this place.
    Unequal(Unlike),
}

/// Where an answer first differs from the recorded one, and what each holds there.
pub(crate) struct Unlike {
    /// The place, by pointer from the case's root.
    pub(crate) at: String,
    /// What the recorded answer holds there.
    pub(crate) recorded: String,
    /// What this engine answered there.
    pub(crate) answered: String,
}

impl std::fmt::Display for Unlike {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "at `{}` it was recorded as {}, and is answered as {}",
            self.at, self.recorded, self.answered
        )
    }
}

/// Returns what `case` comes to: its slot among `slots` is asked its question, and the answer compared.
pub(crate) fn verdict(case: &Case, slots: Slots<'_>) -> Verdict {
    let Some(slot) = slots(case.set, &case.call) else {
        return Verdict::Open;
    };
    let answered = settle::answered(case, slot(&case.arguments));
    difference(settle::recorded(case), answered).map_or(Verdict::Equal, Verdict::Unequal)
}

/// Returns where `answered` first differs from `recorded`; none where they are the same. A place that either side reads nowhere is read on neither.
fn difference(mut recorded: Settled, mut answered: Settled) -> Option<Unlike> {
    let unread: Vec<String> = recorded.unread.union(&answered.unread).cloned().collect();
    for side in [&mut recorded, &mut answered] {
        side.blank(unread.iter());
        side.in_order();
    }
    let [one, other] =
        [&recorded, &answered].map(|side| side.body.get("out").unwrap_or(&Json::Null));
    if let Some(at) = first_difference(one, other, "/out") {
        let shown = |value: &Json| {
            value
                .at(at.strip_prefix("/out").unwrap_or_default())
                .map_or_else(|| "nothing".to_owned(), shown)
        };
        return Some(Unlike {
            recorded: shown(one),
            answered: shown(other),
            at,
        });
    }
    let [ones, others] = [&recorded, &answered].map(|side| {
        side.kinds
            .iter()
            .filter(|(at, _)| at.starts_with("/out/"))
            .map(|(at, kind)| (at.as_str(), *kind))
            .collect::<BTreeMap<&str, Kind>>()
    });
    let at = ones
        .keys()
        .chain(others.keys())
        .find(|at| ones.get(*at) != others.get(*at))?;
    let typed = |kinds: &BTreeMap<&str, Kind>| {
        kinds.get(at).map_or_else(
            || "of no kind".to_owned(),
            |kind| format!("of the kind `{}`", kind.word()),
        )
    };
    Some(Unlike {
        at: (*at).to_owned(),
        recorded: typed(&ones),
        answered: typed(&others),
    })
}

/// Returns the pointer of the first place where two values differ, `at` being theirs; none where they do not.
fn first_difference(one: &Json, other: &Json, at: &str) -> Option<String> {
    if let (Json::Object(ones), Json::Object(others)) = (one, other) {
        return in_objects(ones, others, at);
    }
    if let (Json::Array(ones), Json::Array(others)) = (one, other)
        && ones.len() == others.len()
    {
        return ones
            .iter()
            .zip(others)
            .enumerate()
            .find_map(|(n, (left, right))| {
                first_difference(left, right, &below(at, &n.to_string()))
            });
    }
    (line(one) != line(other)).then(|| at.to_owned())
}

/// Returns where two objects first differ: at a member, or at their own place where only the order of their keys does.
fn in_objects(ones: &[(String, Json)], others: &[(String, Json)], at: &str) -> Option<String> {
    let keys = ones.iter().chain(others).map(|(name, _)| name.as_str());
    for key in keys {
        match (member(ones, key), member(others, key)) {
            (Some(one), Some(other)) => {
                if let Some(deeper) = first_difference(one, other, &below(at, key)) {
                    return Some(deeper);
                }
            }
            (Some(_), None) | (None, Some(_) | None) => return Some(below(at, key)),
        }
    }
    let in_order = ones
        .iter()
        .map(|(name, _)| name)
        .eq(others.iter().map(|(name, _)| name));
    (!in_order).then(|| at.to_owned())
}

/// Returns the member `key` of an object's `members`.
fn member<'a>(members: &'a [(String, Json)], key: &str) -> Option<&'a Json> {
    members
        .iter()
        .find(|(name, _)| name == key)
        .map(|(_, value)| value)
}

/// Returns a value's line, cut to what a finding shows.
fn shown(value: &Json) -> String {
    let written = line(value);
    if written.chars().count() <= SHOWN {
        return written;
    }
    let cut: String = written.chars().take(SHOWN).collect();
    format!("{cut}…")
}
