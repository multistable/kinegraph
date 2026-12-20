// SPDX-License-Identifier: Apache-2.0
//! An answer made ready to compare, the recorded one and this engine's alike, so that two answers that differ only in what a run makes are equal.
//!
//! - **An instant or a span that a run clocked** is read where the recording says so alone: each place of the answer that the case's `moves` marks as a time or a duration holds `null` on both sides once the sets are in order, and `compare.rs` holds the answer there to what JSON writes as the recorded value was. No recorded case held an instant in a member's name when they were counted, on 20 December 2026, so a name is compared as it is written.
//! - **An id that a run drew** is numbered: each that the question does not hold, written as a version-4 UUID or at a place where the slot says its engine drew one, becomes `00000000-0000-4000-8000-` and twelve hexadecimal digits, numbered from the highest of the question's own, in the order in which they are met.
//! - **A set, and a mapping written as pairs,** are put in the order of their members' lines, the deepest first, with every id that the question does not hold and every instant taken out of the line first, so that neither the order the run drew ids in nor its clock gives a member its place or an id its number. Members that tie differ in what a run made alone: where the recording marks their instants, they are the same to the comparison, and either order of them is equal.
//!
//! The order in which ids are met is that of the engine which kinegraph replaces: each member's name before what it holds, and the members of each set and of each mapping written as pairs after all the rest, the mappings first.

use std::collections::{BTreeMap, BTreeSet};

use crate::case::{Case, Moving, Type};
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
    pub(crate) types: Vec<(String, Type)>,
    /// Each place that holds `null` in the place of what the run made, with the value it held.
    pub(crate) unread: BTreeMap<String, Json>,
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
    let marked = clocked.map(|(at, _)| at.clone()).collect();
    settled(case, out, case.types.clone(), &marked, &BTreeSet::new())
}

/// Returns what this engine answered `case`, settled.
pub(crate) fn answered(case: &Case, answer: Answer) -> Settled {
    let asked = case.types.iter().filter(|(at, _)| at.starts_with("/in/"));
    let mut typed: Vec<(String, Type)> = asked.cloned().collect();
    match answer {
        Answer::Refused(error) => {
            let refused = Json::Object(vec![("error".to_owned(), Json::Text(error))]);
            let out = Json::Object(vec![("refused".to_owned(), refused)]);
            settled(case, out, typed, &BTreeSet::new(), &BTreeSet::new())
        }
        Answer::Returned(Returned {
            value,
            left,
            types,
            drawn,
        }) => {
            let mut out = vec![("returned".to_owned(), value)];
            if !left.is_empty() {
                out.push(("left".to_owned(), Json::Object(left)));
            }
            typed.extend(types.into_iter().filter(|(at, _)| at.starts_with("/out/")));
            let drawn = drawn.into_iter().collect();
            settled(case, Json::Object(out), typed, &BTreeSet::new(), &drawn)
        }
    }
}

/// Returns the question of `case` with `out`, settled: each place of `out` that `marked` holds holds `null` once the sets are in order.
fn settled(
    case: &Case,
    out: Json,
    types: Vec<(String, Type)>,
    marked: &BTreeSet<String>,
    drawn: &BTreeSet<String>,
) -> Settled {
    let body = Json::Object(vec![
        ("in".to_owned(), case.arguments.clone()),
        ("out".to_owned(), out),
    ]);
    let mut settled = Settled {
        body,
        types,
        unread: BTreeMap::new(),
    };
    let fixed = numbered(&settled, &case.arguments, drawn);
    settled.body = replaced(&settled.body, "", &fixed, drawn);
    let renamed = |at: &String| in_place_of(at, &fixed.ids);
    settled.types = settled
        .types
        .iter()
        .map(|(at, value_type)| (renamed(at), *value_type))
        .collect();
    let mut marked: Vec<String> = marked
        .iter()
        .filter(|at| at.starts_with("/out/"))
        .map(renamed)
        .collect();
    settled.in_order(&mut marked, &fixed.asked);
    settled.blank(marked.iter());
    settled
}

impl Settled {
    /// Puts `null` at each of `places` that holds a value, and keeps the value in `unread`.
    pub(crate) fn blank<'a>(&mut self, places: impl Iterator<Item = &'a String>) {
        for at in places {
            if let Some(value) = self.body.at_mut(at) {
                let held = std::mem::replace(value, Json::Null);
                self.unread.entry(at.clone()).or_insert(held);
            }
        }
    }

    /// Puts each set, and each mapping written as pairs, in the order of its members, the deepest first, ranked with the ids that are not `asked` taken out; moves every place listed below a member with it, those of `places` among them.
    fn in_order(&mut self, places: &mut [String], asked: &BTreeSet<String>) {
        let mut unordered: Vec<(String, Type)> = self
            .types
            .iter()
            .filter(|(_, value_type)| unordered(*value_type))
            .cloned()
            .collect();
        unordered.sort_by_key(|(at, _)| at.len());
        for (at, _) in unordered.iter().rev() {
            let Some(Json::Array(members)) = self.body.at_mut(at) else {
                continue;
            };
            let mut order: Vec<usize> = (0..members.len()).collect();
            order.sort_by_cached_key(|n| members.get(*n).map(|member| standing(member, asked)));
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
            self.types = self
                .types
                .iter()
                .map(|(place, value_type)| (moved(place), *value_type))
                .collect();
            self.unread = std::mem::take(&mut self.unread)
                .into_iter()
                .map(|(place, value)| (moved(&place), value))
                .collect();
            for place in places.iter_mut() {
                *place = moved(place);
            }
        }
    }
}

/// Returns whether the members of a value of `value_type` stand in no order.
fn unordered(value_type: Type) -> bool {
    match value_type {
        Type::Set | Type::Pairs => true,
        Type::Integer
        | Type::Nan
        | Type::Inf
        | Type::NegativeInf
        | Type::DateTime
        | Type::Date
        | Type::Duration
        | Type::Bytes
        | Type::Base64 => false,
    }
}

/// Returns where a member stands among the others: its line, with every id that is not `asked` and every instant taken out. A pair stands with its key first, so where its key does.
fn standing(member: &Json, asked: &BTreeSet<String>) -> String {
    let kept = rewritten(&line(member), |id| {
        asked.get(id).map_or_else(String::new, String::clone)
    });
    untimed(&kept)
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

/// The fixed id of each id that the run drew, and the ids that the question holds.
struct Fixed {
    /// The question's own ids, which keep their text.
    asked: BTreeSet<String>,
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
    let none = BTreeSet::new();
    let mut texts_asked = Vec::new();
    texts(arguments, "/in", &[], [&none, &none], &mut texts_asked);
    let asked: BTreeSet<String> = texts_asked
        .iter()
        .flat_map(|met| uuids(met.text()))
        .map(str::to_owned)
        .collect();
    let taken = asked
        .iter()
        .filter_map(|id| id.strip_prefix(FIXED_ID))
        .filter_map(|number| u64::from_str_radix(number, 16).ok());
    let mut next = taken.max().unwrap_or(0) + 1;
    let mut unordered: Vec<String> = Vec::new();
    for wanted in [Type::Pairs, Type::Set] {
        let listed = settled
            .types
            .iter()
            .filter(|(_, value_type)| *value_type == wanted);
        unordered.extend(listed.map(|(at, _)| at.clone()));
    }
    let mut met = Vec::new();
    texts(&settled.body, "", &unordered, [drawn, &asked], &mut met);
    let mut ids = BTreeMap::new();
    let mut whole = BTreeMap::new();
    let mut number = |table: &mut BTreeMap<String, String>, id: &str| {
        if !asked.contains(id) && !table.contains_key(id) {
            table.insert(id.to_owned(), format!("{FIXED_ID}{next:012x}"));
            next += 1;
        }
    };
    for text in &met {
        match text {
            Met::Text(text) => {
                for id in uuids(text) {
                    number(&mut ids, id);
                }
            }
            Met::Drawn(id) => number(&mut whole, id),
        }
    }
    Fixed { asked, ids, whole }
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

/// Adds the texts of `value`, at `at`, to `met`, in the order in which ids are met; the members of each place of `unordered` after all the rest, in that order, each set in the order in which `in_order` ranks its members. Of `places`, the first holds where the engine says it drew an id, and the second the question's own ids.
fn texts(
    value: &Json,
    at: &str,
    unordered: &[String],
    places: [&BTreeSet<String>; 2],
    met: &mut Vec<Met>,
) {
    let [drawn, asked] = places;
    let mut later = BTreeMap::new();
    ordered_texts(value, at, unordered, drawn, &mut later, met);
    for place in unordered {
        let Some(members) = later.remove(place) else {
            continue;
        };
        let members = match members {
            Json::Array(mut items) => {
                items.sort_by_cached_key(|item| standing(item, asked));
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

/// Returns `text` with each instant spelled in it taken out.
fn untimed(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((start, length)) = first_instant(rest) {
        kept.push_str(rest.get(..start).unwrap_or_default());
        rest = rest.get(start + length..).unwrap_or_default();
    }
    kept.push_str(rest);
    kept
}

/// Returns where the first instant spelled in `text` starts, and its length.
fn first_instant(text: &str) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    (0..bytes.len()).find_map(|start| Some((start, instant(bytes.get(start..)?)?)))
}

/// Returns the length of the instant that `bytes` begin with, spelled as the engine that kinegraph replaces writes one: `YYYY-MM-DD`, `T` or a space, `hh:mm:ss`, then a point and up to six digits of the second, then `Z` or `+hh:mm` or `-hh:mm`, each of the last two where it is written; none where they begin with none.
fn instant(bytes: &[u8]) -> Option<usize> {
    const FORM: &[u8; 19] = b"0000-00-00T00:00:00";
    let opening = bytes.get(..FORM.len())?;
    let held = opening.iter().zip(FORM).all(|(byte, form)| match form {
        b'0' => byte.is_ascii_digit(),
        b'T' => matches!(byte, b'T' | b' '),
        other => byte == other,
    });
    if !held {
        return None;
    }
    let mut end = FORM.len();
    if bytes.get(end) == Some(&b'.') {
        let rest = bytes.get(end + 1..).unwrap_or_default();
        let digits = rest
            .iter()
            .take(6)
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        if digits > 0 {
            end += 1 + digits;
        }
    }
    match bytes.get(end..).unwrap_or_default() {
        [b'Z', ..] => end += 1,
        [b'+' | b'-', h, o, b':', m, i, ..]
            if [h, o, m, i].iter().all(|digit| digit.is_ascii_digit()) =>
        {
            end += 6;
        }
        _ => {}
    }
    Some(end)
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
