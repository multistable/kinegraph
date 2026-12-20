// SPDX-License-Identifier: Apache-2.0
//! An answer made ready to compare, the recorded one and this engine's alike, so that two answers that differ only in what a run makes are equal.
//!
//! - **An instant or a span that a run clocked** is read where the recording says so alone: each place of the answer that the case's `moves` marks as a time or a duration holds `null` on both sides once the sets are in order, and `compare.rs` holds the answer there to what JSON writes as the recorded value was. A time mark whose last step is itself an instant names a member's name: the name, and what it holds, are compared as they are written. No recorded case held an instant in a member's name when they were counted, on 20 December 2026.
//! - **An id that a run drew** is numbered: each that the question does not hold, written as a version-4 UUID or at a place where the slot says its engine drew one, becomes `00000000-0000-4000-8000-` and twelve hexadecimal digits, numbered from the highest of the question's own, in the order in which they are met.
//! - **A set, and a mapping written as pairs,** are put in the order of their members, the deepest first. A member is ranked by its line with what a run makes taken out: every id that the question does not hold, every instant, what stands where the slot says its engine drew an id, and each span that the recording marks below the set, read at each member's own place. Members that tie are ranked by their lines with the spans and the ids not yet numbered taken out, those met outside every set holding their numbers. So neither the order in which the run drew ids nor its clock gives a member its place, and members that differ only in the question's instants, or in an id met before the set, stand in one order.
//!
//!   Four limits stand, which no recorded case met when they were counted, on 20 December 2026:
//!   - An instant that the run clocked is read in the second ranking: a set of one and of an instant of the question is unequal where the question's lies between the recorded instant and this run's. Of the 44 recorded pairs that held both, none had members that tie in the first ranking.
//!   - Members that tie in both rankings keep the answer's order: a set whose members differ only in ids met in no place outside every set, such as `[[a, b], [b, c]]`, is equal in one order and unequal in the other. None of the 14,052 recorded sets and pairs had such members.
//!   - A span is read at each member's own place, so it takes out of every member what stands there, whether the run made it or not, and members that differ only there tie in both rankings and keep the answer's order. Where a span is marked in one member and not at the same place in another, as in `[{"ms": 0, "n": 1}, {"ms": 9, "n": 1}]` with only `/0/ms` marked, the set is equal answered in one order and unequal in the other; a span that is itself a member puts every member at `null`. None of the 14,052 recorded sets and pairs had members that tie in both rankings and differ, and none of the 134 recorded spans was a member.
//!   - A span is read at each member's own place with the rest of its pointer as it is written, so one below a set within the set is read at the index that it names there, whichever inner member stands at it once that set is in order; and its pointer names an outer index, so an inner set that stands at another outer index in the answer is ranked by the span's value. None of the recorded spans stood in a set within a set.
//!
//! The order in which ids are met is that of the engine which kinegraph replaces: each member's name before what it holds, and the members of each set and of each mapping written as pairs after all the rest, the mappings first. Those met outside every set are numbered first; the sets are put in order; then the members of each are met in the order in which they stand.

use std::collections::{BTreeMap, BTreeSet};

use crate::case::{Case, Moving, Type};
use crate::json::{Json, below};
use crate::line::line;
use crate::slots::{Answer, Returned};

mod ids;

use ids::{Fixed, in_place_of, replaced};

/// A case's question with an answer, ready to compare.
pub(crate) struct Settled {
    /// `{"in": …, "out": …}`, the answer's wording aside.
    pub(crate) body: Json,
    /// What JSON cannot say of a value, by place, in the order listed.
    pub(crate) types: Vec<(String, Type)>,
    /// Each place that holds `null` in the place of what the run made, with the value it held.
    pub(crate) unread: BTreeMap<String, Json>,
}

/// What a run made, by place: what is read nowhere, what no member is ranked by, and where an engine drew an id.
struct Made {
    /// Each place that holds `null` once the sets are in order.
    marked: BTreeSet<String>,
    /// Each place of a span that the recording marks.
    spans: BTreeSet<String>,
    /// Each place where the slot says its engine drew an id.
    drawn: BTreeSet<String>,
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
    let clocked = case.moves.iter().filter(|(at, why)| match why {
        Moving::Time => !names_an_instant(at),
        Moving::Duration => true,
        Moving::Id => false,
    });
    let made = Made {
        marked: clocked.map(|(at, _)| at.clone()).collect(),
        spans: spans(case),
        drawn: BTreeSet::new(),
    };
    settled(case, out, case.types.clone(), &made)
}

/// Returns what this engine answered `case`, settled.
pub(crate) fn answered(case: &Case, answer: Answer) -> Settled {
    let asked = case.types.iter().filter(|(at, _)| at.starts_with("/in/"));
    let mut typed: Vec<(String, Type)> = asked.cloned().collect();
    let mut made = Made {
        marked: BTreeSet::new(),
        spans: spans(case),
        drawn: BTreeSet::new(),
    };
    match answer {
        Answer::Refused(error) => {
            let refused = Json::Object(vec![("error".to_owned(), Json::Text(error))]);
            let out = Json::Object(vec![("refused".to_owned(), refused)]);
            settled(case, out, typed, &made)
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
            made.drawn = drawn.into_iter().collect();
            settled(case, Json::Object(out), typed, &made)
        }
    }
}

/// Returns each place of a span that the recording of `case` marks.
fn spans(case: &Case) -> BTreeSet<String> {
    let measured = case.moves.iter().filter(|(_, why)| match why {
        Moving::Duration => true,
        Moving::Time | Moving::Id => false,
    });
    measured.map(|(at, _)| at.clone()).collect()
}

/// Returns whether the last step of `at` is itself an instant, so that it names a member's name and not a value.
fn names_an_instant(at: &str) -> bool {
    let last = at.rsplit_once('/').map_or(at, |(_, last)| last);
    !last.is_empty() && instant(last.as_bytes()) == Some(last.len())
}

/// Returns the question of `case` with `out`, settled: each place of `out` that `made` marks holds `null` once the sets are in order.
fn settled(case: &Case, out: Json, types: Vec<(String, Type)>, made: &Made) -> Settled {
    let body = Json::Object(vec![
        ("in".to_owned(), case.arguments.clone()),
        ("out".to_owned(), out),
    ]);
    let mut settled = Settled {
        body,
        types,
        unread: BTreeMap::new(),
    };
    let mut places = Places {
        marked: made
            .marked
            .iter()
            .filter(|at| at.starts_with("/out/"))
            .cloned()
            .collect(),
        drawn: made.drawn.iter().cloned().collect(),
    };
    let mut unordered: Vec<String> = Vec::new();
    for wanted in [Type::Pairs, Type::Set] {
        let listed = settled
            .types
            .iter()
            .filter(|(_, value_type)| *value_type == wanted);
        unordered.extend(listed.map(|(at, _)| at.clone()));
    }
    let mut fixed = Fixed::of(&case.arguments);
    let later = fixed.number_outside(&settled.body, &unordered, &made.drawn);
    settled.in_order(&mut places, &made.spans, &fixed);
    let drawn: BTreeSet<String> = places.drawn.into_iter().collect();
    fixed.number_within(&settled.body, &later, &drawn);
    settled.body = replaced(&settled.body, "", &fixed, &drawn);
    let renamed = |at: &String| in_place_of(at, &fixed);
    settled.types = settled
        .types
        .iter()
        .map(|(at, value_type)| (renamed(at), *value_type))
        .collect();
    let marked: Vec<String> = places.marked.iter().map(renamed).collect();
    settled.blank(marked.iter());
    settled
}

/// The places that move with the member that holds them when a set is put in order.
struct Places {
    /// Each place that holds `null` once the sets are in order.
    marked: Vec<String>,
    /// Each place where the slot says its engine drew an id.
    drawn: Vec<String>,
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

    /// Puts each set, and each mapping written as pairs, in the order of its members, the deepest first, each member ranked as `standing` says, with `spans` and the ids that `fixed` holds; moves every place listed below a member with it, those of `places` among them.
    fn in_order(&mut self, places: &mut Places, spans: &BTreeSet<String>, fixed: &Fixed) {
        let mut unordered: Vec<(String, Type)> = self
            .types
            .iter()
            .filter(|(_, value_type)| unordered(*value_type))
            .cloned()
            .collect();
        unordered.sort_by_key(|(at, _)| at.len());
        for (at, _) in unordered.iter().rev() {
            let Some(Json::Array(members)) = self.body.at(at) else {
                continue;
            };
            let drawn: BTreeSet<String> = places.drawn.iter().cloned().collect();
            let ranks: Vec<(String, String)> = members
                .iter()
                .enumerate()
                .map(|(n, member)| standing(member, at, n, (spans, &drawn), fixed))
                .collect();
            let mut order: Vec<usize> = (0..members.len()).collect();
            order.sort_by(|one, other| ranks.get(*one).cmp(&ranks.get(*other)));
            if let Some(Json::Array(members)) = self.body.at_mut(at) {
                let before = std::mem::take(members);
                *members = order
                    .iter()
                    .filter_map(|n| before.get(*n).cloned())
                    .collect();
            }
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
            for place in places.marked.iter_mut().chain(places.drawn.iter_mut()) {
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

/// Returns where `member`, the `n`th of the set at `set`, stands among the others: first its line with every id that the question does not hold and every instant taken out, then its line with the ids that `fixed` numbered in their place and those it did not taken out. In both, what stands where an engine drew an id is taken out as such an id is, and each span marked below the set, read at this member, holds `null`. A pair stands with its key first, so where its key does.
fn standing(
    member: &Json,
    set: &str,
    n: usize,
    made: (&BTreeSet<String>, &BTreeSet<String>),
    fixed: &Fixed,
) -> (String, String) {
    let (spans, drawn) = made;
    let mut ranked = member.clone();
    for span in spans {
        let Some(rest) = span
            .strip_prefix(set)
            .and_then(|rest| rest.strip_prefix('/'))
        else {
            continue;
        };
        let deeper = rest.split_once('/').map_or("", |(_, deeper)| deeper);
        let place = if deeper.is_empty() {
            String::new()
        } else {
            format!("/{deeper}")
        };
        if let Some(value) = ranked.at_mut(&place) {
            *value = Json::Null;
        }
    }
    let written = line(&replaced(
        &ranked,
        &below(set, &n.to_string()),
        fixed,
        drawn,
    ));
    (untimed(&fixed.unnumbered(&written)), written)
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
