// SPDX-License-Identifier: Apache-2.0
//! An answer made ready to compare, the recorded one and this engine's alike, so that two answers that differ only in what a run makes are equal.
//!
//! - **An instant or a span that a run clocked** is read nowhere: each place that the case's `moves` marks as a time or a duration, and each that the slot says its engine clocked, holds `null` on both sides, whatever order the instants stood in.
//! - **An id that a run drew** is numbered: each that the question does not hold, written as a version-4 UUID or at a place where the slot says its engine drew one, becomes `00000000-0000-4000-8000-` and twelve hexadecimal digits, numbered from the highest of the question's own, in the order in which they are met.
//! - **A set, and a mapping written as pairs,** are put in the order of their members' lines, the deepest first, with every id taken out of the line first, so that the order the run drew them in gives no id its number.
//!
//! The order in which ids are met is that of the engine which kinegraph replaces: each member's name before what it holds, and the members of each set and of each mapping written as pairs after all the rest, the mappings first.

use std::collections::{BTreeMap, BTreeSet};

use crate::case::{Case, Kind, Moving};
use crate::json::{Json, below};
use crate::line::line;
use crate::slots::{Answer, Returned};

/// How every fixed id begins: its last twelve hexadecimal digits are its number, from 1.
const FIXED_ID: &str = "00000000-0000-4000-8000-";

/// The length of an id written as a version-4 UUID.
const UUID: usize = 36;

/// A case's question with an answer, ready to compare.
pub(crate) struct Settled {
    /// `{"in": …, "out": …}`, the answer's wording aside.
    pub(crate) body: Json,
    /// What JSON cannot say of a value, by place, in the order listed.
    pub(crate) kinds: Vec<(String, Kind)>,
    /// The places that are not compared, which hold `null`.
    pub(crate) unread: BTreeSet<String>,
}

/// Returns the answer that `case` recorded, settled.
pub(crate) fn recorded(case: &Case) -> Settled {
    let out = match &case.out {
        Json::Object(members) => Json::Object(
            members
                .iter()
                .filter(|(name, _)| name != "note")
                .cloned()
                .collect(),
        ),
        other @ (Json::Null | Json::Bool(_) | Json::Number(_) | Json::Text(_) | Json::Array(_)) => {
            other.clone()
        }
    };
    let clocked = case.moves.iter().filter(|(_, why)| match why {
        Moving::Time | Moving::Duration => true,
        Moving::Id => false,
    });
    let unread = clocked.map(|(at, _)| at.clone()).collect();
    settled(case, out, case.kinds.clone(), &unread, &BTreeSet::new())
}

/// Returns what this engine answered `case`, settled.
pub(crate) fn answered(case: &Case, answer: Answer) -> Settled {
    let asked = case.kinds.iter().filter(|(at, _)| at.starts_with("/in/"));
    let mut kinds: Vec<(String, Kind)> = asked.cloned().collect();
    match answer {
        Answer::Refused(error) => {
            let refused = Json::Object(vec![("error".to_owned(), Json::Text(error))]);
            let out = Json::Object(vec![("refused".to_owned(), refused)]);
            settled(case, out, kinds, &BTreeSet::new(), &BTreeSet::new())
        }
        Answer::Returned(Returned {
            value,
            left,
            types,
            clocked,
            drawn,
        }) => {
            let mut out = vec![("returned".to_owned(), value)];
            if !left.is_empty() {
                out.push(("left".to_owned(), Json::Object(left)));
            }
            kinds.extend(types.into_iter().filter(|(at, _)| at.starts_with("/out/")));
            let [clocked, drawn] = [clocked, drawn].map(|places| places.into_iter().collect());
            settled(case, Json::Object(out), kinds, &clocked, &drawn)
        }
    }
}

/// Returns the question of `case` with `out`, settled.
fn settled(
    case: &Case,
    out: Json,
    kinds: Vec<(String, Kind)>,
    unread: &BTreeSet<String>,
    drawn: &BTreeSet<String>,
) -> Settled {
    let body = Json::Object(vec![
        ("in".to_owned(), case.arguments.clone()),
        ("out".to_owned(), out),
    ]);
    let mut settled = Settled {
        body,
        kinds,
        unread: BTreeSet::new(),
    };
    settled.blank(unread.iter().filter(|at| at.starts_with("/out/")));
    let fixed = numbered(&settled, &case.arguments, drawn);
    settled.body = replaced(&settled.body, "", &fixed, drawn);
    let renamed = |at: &String| in_place_of(at, &fixed.ids);
    settled.kinds = settled
        .kinds
        .iter()
        .map(|(at, kind)| (renamed(at), *kind))
        .collect();
    settled.unread = settled.unread.iter().map(renamed).collect();
    settled.in_order();
    settled
}

impl Settled {
    /// Puts `null` at each of `places` that holds a value, and reads it no more.
    pub(crate) fn blank<'a>(&mut self, places: impl Iterator<Item = &'a String>) {
        for at in places {
            if let Some(value) = self.body.at_mut(at) {
                *value = Json::Null;
                self.unread.insert(at.clone());
            }
        }
    }

    /// Puts each set, and each mapping written as pairs, in the order of its members, the deepest first, and moves every place listed below a member with it.
    pub(crate) fn in_order(&mut self) {
        let mut unordered: Vec<(String, Kind)> = self
            .kinds
            .iter()
            .filter(|(_, kind)| unordered(*kind))
            .cloned()
            .collect();
        unordered.sort_by_key(|(at, _)| at.len());
        for (at, kind) in unordered.iter().rev() {
            let Some(Json::Array(members)) = self.body.at_mut(at) else {
                continue;
            };
            // A pair stands where its key does.
            let ranked = |member: &Json| {
                if let (Kind::Pairs, Json::Array(pair)) = (kind, member) {
                    standing(pair.first().unwrap_or(member))
                } else {
                    standing(member)
                }
            };
            let mut order: Vec<usize> = (0..members.len()).collect();
            order.sort_by_cached_key(|n| members.get(*n).map(ranked));
            let before = std::mem::take(members);
            *members = order
                .iter()
                .filter_map(|n| before.get(*n).cloned())
                .collect();
            let now_at: BTreeMap<String, String> = order
                .iter()
                .enumerate()
                .map(|(new, old)| (below(at, &old.to_string()), below(at, &new.to_string())))
                .collect();
            let moved = |place: &String| moved(place, at, &now_at);
            self.kinds = self
                .kinds
                .iter()
                .map(|(place, kind)| (moved(place), *kind))
                .collect();
            self.unread = self.unread.iter().map(moved).collect();
        }
    }
}

/// Returns whether the members of a value of `kind` stand in no order.
fn unordered(kind: Kind) -> bool {
    match kind {
        Kind::Set | Kind::Pairs => true,
        Kind::Integer
        | Kind::Nan
        | Kind::Inf
        | Kind::NegativeInf
        | Kind::DateTime
        | Kind::Date
        | Kind::Duration
        | Kind::Bytes
        | Kind::Base64 => false,
    }
}

/// Returns where a member stands among the others: by its line with every id taken out, then by its whole line.
fn standing(member: &Json) -> (String, String) {
    let written = line(member);
    (undrawn(&written), written)
}

/// Returns `place` by where it stands now, where it lies under the array at `at`, whose members moved as `now_at` says.
fn moved(place: &str, at: &str, now_at: &BTreeMap<String, String>) -> String {
    let Some(rest) = place
        .strip_prefix(at)
        .and_then(|rest| rest.strip_prefix('/'))
    else {
        return place.to_owned();
    };
    let (index, deeper) = rest
        .split_once('/')
        .map_or((rest, None), |(index, deeper)| (index, Some(deeper)));
    match now_at.get(&below(at, index)) {
        Some(now) => deeper.map_or_else(|| now.clone(), |deeper| format!("{now}/{deeper}")),
        None => place.to_owned(),
    }
}

/// The fixed id of each id that the run drew.
struct Fixed {
    /// By its text, for one written as a version-4 UUID.
    ids: BTreeMap<String, String>,
    /// By the text of its value, for one at a place where the engine says it drew an id.
    whole: BTreeMap<String, String>,
}

/// What stands at a place where the engine says it drew an id: its text, or the line of a value that is no text.
fn whole(value: &Json) -> String {
    value.text().map_or_else(|| line(value), str::to_owned)
}

/// Returns the fixed id of each id drawn, numbered in the order met after the highest that the question holds.
fn numbered(settled: &Settled, arguments: &Json, drawn: &BTreeSet<String>) -> Fixed {
    let mut asked = Vec::new();
    texts(arguments, "/in", &[], &BTreeSet::new(), &mut asked);
    let fixed: BTreeSet<&str> = asked.iter().flat_map(|met| uuids(met.text())).collect();
    let taken = fixed
        .iter()
        .filter_map(|id| id.strip_prefix(FIXED_ID))
        .filter_map(|number| u64::from_str_radix(number, 16).ok());
    let mut next = taken.max().unwrap_or(0) + 1;
    let mut unordered: Vec<String> = Vec::new();
    for wanted in [Kind::Pairs, Kind::Set] {
        let listed = settled.kinds.iter().filter(|(_, kind)| *kind == wanted);
        unordered.extend(listed.map(|(at, _)| at.clone()));
    }
    let mut met = Vec::new();
    texts(&settled.body, "", &unordered, drawn, &mut met);
    let mut numbered = Fixed {
        ids: BTreeMap::new(),
        whole: BTreeMap::new(),
    };
    let mut number = |table: &mut BTreeMap<String, String>, id: &str| {
        if !fixed.contains(id) && !table.contains_key(id) {
            table.insert(id.to_owned(), format!("{FIXED_ID}{next:012x}"));
            next += 1;
        }
    };
    for text in &met {
        match text {
            Met::Text(text) => {
                for id in uuids(text) {
                    number(&mut numbered.ids, id);
                }
            }
            Met::Drawn(id) => number(&mut numbered.whole, id),
        }
    }
    numbered
}

/// A text met in a value: one that may hold ids, or a whole id that the engine says it drew.
enum Met {
    /// A text, or a member's name.
    Text(String),
    /// What stands at a place where the engine drew an id.
    Drawn(String),
}

impl Met {
    /// Returns the text met.
    fn text(&self) -> &str {
        match self {
            Self::Text(text) | Self::Drawn(text) => text,
        }
    }
}

/// Adds the texts of `value`, at `at`, to `met`, in the order in which ids are met; the members of each place of `unordered` after all the rest, in that order, each set in the order of its members' lines with the ids taken out.
fn texts(
    value: &Json,
    at: &str,
    unordered: &[String],
    drawn: &BTreeSet<String>,
    met: &mut Vec<Met>,
) {
    let mut later = BTreeMap::new();
    ordered_texts(value, at, unordered, drawn, &mut later, met);
    for place in unordered {
        let Some(members) = later.remove(place) else {
            continue;
        };
        let members = match members {
            Json::Array(mut items) => {
                items.sort_by_cached_key(|item| undrawn(&line(item)));
                Json::Array(items)
            }
            other @ (Json::Null
            | Json::Bool(_)
            | Json::Number(_)
            | Json::Text(_)
            | Json::Object(_)) => other,
        };
        ordered_texts(&members, place, &[], drawn, &mut BTreeMap::new(), met);
    }
}

/// Adds the texts of `value` outside the places of `unordered` to `met`; those that stand at one are put in `later`, by place.
fn ordered_texts(
    value: &Json,
    at: &str,
    unordered: &[String],
    drawn: &BTreeSet<String>,
    later: &mut BTreeMap<String, Json>,
    met: &mut Vec<Met>,
) {
    if unordered.iter().any(|place| place == at) {
        later.insert(at.to_owned(), value.clone());
        return;
    }
    if drawn.contains(at) {
        met.push(Met::Drawn(whole(value)));
        return;
    }
    match value {
        Json::Text(text) => met.push(Met::Text(text.clone())),
        Json::Array(items) => {
            for (n, item) in items.iter().enumerate() {
                ordered_texts(
                    item,
                    &below(at, &n.to_string()),
                    unordered,
                    drawn,
                    later,
                    met,
                );
            }
        }
        Json::Object(members) => {
            for (name, item) in members {
                met.push(Met::Text(name.clone()));
                ordered_texts(item, &below(at, name), unordered, drawn, later, met);
            }
        }
        Json::Null | Json::Bool(_) | Json::Number(_) => {}
    }
}

/// Returns `value`, at `at`, with each id that the run drew in the place of its fixed one.
fn replaced(value: &Json, at: &str, fixed: &Fixed, drawn: &BTreeSet<String>) -> Json {
    if drawn.contains(at)
        && let Some(id) = fixed.whole.get(&whole(value))
    {
        return Json::Text(id.clone());
    }
    match value {
        Json::Text(text) => Json::Text(in_place_of(text, &fixed.ids)),
        Json::Array(items) => Json::Array(
            items
                .iter()
                .enumerate()
                .map(|(n, item)| replaced(item, &below(at, &n.to_string()), fixed, drawn))
                .collect(),
        ),
        Json::Object(members) => Json::Object(
            members
                .iter()
                .map(|(name, item)| {
                    let item = replaced(item, &below(at, name), fixed, drawn);
                    (in_place_of(name, &fixed.ids), item)
                })
                .collect(),
        ),
        Json::Null | Json::Bool(_) | Json::Number(_) => value.clone(),
    }
}

/// Returns `text` with each id written as a version-4 UUID in it put as `ids` gives it, and each that `ids` lacks as it is.
fn in_place_of(text: &str, ids: &BTreeMap<String, String>) -> String {
    rewritten(text, |id| ids.get(id).map_or(id, String::as_str).to_owned())
}

/// Returns `text` with each id written as a version-4 UUID taken out.
fn undrawn(text: &str) -> String {
    rewritten(text, |_| String::new())
}

/// Returns `text` with each id written as a version-4 UUID in it put as `put` gives it.
fn rewritten(text: &str, put: impl Fn(&str) -> String) -> String {
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((start, id)) = first_uuid(rest) {
        written.push_str(rest.get(..start).unwrap_or_default());
        written.push_str(&put(id));
        rest = rest.get(start + UUID..).unwrap_or_default();
    }
    written.push_str(rest);
    written
}

/// Returns each id in `text` written as a version-4 UUID, in order.
fn uuids(text: &str) -> Vec<&str> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some((start, id)) = first_uuid(rest) {
        found.push(id);
        rest = rest.get(start + UUID..).unwrap_or_default();
    }
    found
}

/// Returns the first id in `text` written as a version-4 UUID, in lower case, with where it starts.
fn first_uuid(text: &str) -> Option<(usize, &str)> {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(UUID - 1)).find_map(|start| {
        let candidate = bytes.get(start..start + UUID)?;
        let held = candidate.iter().enumerate().all(|(n, byte)| match n {
            8 | 13 | 18 | 23 => *byte == b'-',
            14 => *byte == b'4',
            19 => matches!(byte, b'8' | b'9' | b'a' | b'b'),
            _ => matches!(byte, b'0'..=b'9' | b'a'..=b'f'),
        });
        held.then(|| text.get(start..start + UUID).map(|id| (start, id)))
            .flatten()
    })
}
