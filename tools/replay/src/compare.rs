// SPDX-License-Identifier: Apache-2.0
//! Whether this engine answers a case as it was recorded: its answer and the recorded one, each settled (`settle.rs`), are the same line, and say the same of what JSON cannot say, a refusal's wording aside. So a number keeps its text, `1` is not `1.0`, and the order of an object's keys counts.

use std::collections::BTreeMap;

use crate::case::{Case, Type};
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
    difference(&settle::recorded(case), answered).map_or(Verdict::Equal, Verdict::Unequal)
}

/// Returns where `answered` first differs from `recorded`; none where they are the same.
///
/// The recording alone says what is not compared: its places of an instant or a span that the run clocked hold `null` on both sides, and the answer must hold there what JSON writes as the recorded value was, a text where an instant was and a number where a span was. Each of those places is judged before the rest of the answer, in the order of its pointer.
fn difference(recorded: &Settled, mut answered: Settled) -> Option<Unlike> {
    let marked = &recorded.unread;
    for (at, value) in marked {
        let held = answered.body.at(at);
        if held.map(Json::written_as) != Some(value.written_as()) {
            return Some(Unlike {
                at: at.clone(),
                recorded: format!("{} that the run made", value.written_as()),
                answered: held.map_or_else(|| "nothing".to_owned(), shown),
            });
        }
    }
    answered.blank(marked.keys());
    let [one, other] =
        [recorded, &answered].map(|side| side.body.get("out").unwrap_or(&Json::Null));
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
    let [ones, others] = [recorded, &answered].map(|side| {
        side.types
            .iter()
            .filter(|(at, _)| at.starts_with("/out/"))
            .map(|(at, value_type)| (at.as_str(), *value_type))
            .collect::<BTreeMap<&str, Type>>()
    });
    let at = ones
        .keys()
        .chain(others.keys())
        .find(|at| ones.get(*at) != others.get(*at))?;
    let typed = |types: &BTreeMap<&str, Type>| {
        types.get(at).map_or_else(
            || "of no type".to_owned(),
            |value_type| format!("of the type `{}`", value_type.word()),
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
    if let (Json::Object(_), Json::Object(_)) = (one, other) {
        return in_objects(one, other, at);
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

/// Returns where two objects first differ: at a member, the keys of `one` first and then those that only `other` holds, or at their own place where only the order of their keys does.
fn in_objects(one: &Json, other: &Json, at: &str) -> Option<String> {
    let [ones, others] = [one, other].map(|object| object.members().unwrap_or_default());
    let only_others = others.iter().filter(|(name, _)| one.get(name).is_none());
    for (key, _) in ones.iter().chain(only_others) {
        let (Some(left), Some(right)) = (one.get(key), other.get(key)) else {
            return Some(below(at, key));
        };
        if let Some(deeper) = first_difference(left, right, &below(at, key)) {
            return Some(deeper);
        }
    }
    let in_order = ones
        .iter()
        .map(|(name, _)| name)
        .eq(others.iter().map(|(name, _)| name));
    (!in_order).then(|| at.to_owned())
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
