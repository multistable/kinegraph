// SPDX-License-Identifier: Apache-2.0
//! The ids that a run drew, numbered in the order in which they are met, after the highest that the question holds: those met outside every set first, then the members of each set and of each mapping written as pairs, as they stand.

use std::collections::{BTreeMap, BTreeSet};

use crate::json::{Json, below};
use crate::line::line;

/// How every fixed id begins: its last twelve hexadecimal digits are its number, from 1.
const FIXED_ID: &str = "00000000-0000-4000-8000-";

/// The length of an id written as a version-4 UUID.
const UUID: usize = 36;

/// The ids that the question holds, and the fixed id of each id that the run drew, as far as they are numbered.
pub(super) struct Fixed {
    /// The question's own ids, which keep their text.
    asked: BTreeSet<String>,
    /// By its text, for one written as a version-4 UUID.
    ids: BTreeMap<String, String>,
    /// By the text of its value, for one at a place where the engine says it drew an id.
    whole: BTreeMap<String, String>,
    /// The number of the next id to be numbered.
    next: u64,
}

impl Fixed {
    /// Returns the ids that the question `arguments` holds, and none of the run's numbered yet: the first will be numbered after the highest of the question's.
    pub(super) fn of(arguments: &Json) -> Self {
        let mut met = Vec::new();
        let none = BTreeSet::new();
        ordered_texts(arguments, "/in", &[], &none, &mut BTreeSet::new(), &mut met);
        let asked: BTreeSet<String> = met
            .iter()
            .flat_map(|met| uuids(met.text()))
            .map(str::to_owned)
            .collect();
        let taken = asked
            .iter()
            .filter_map(|id| id.strip_prefix(FIXED_ID))
            .filter_map(|number| u64::from_str_radix(number, 16).ok());
        let next = taken.max().unwrap_or(0) + 1;
        Self {
            asked,
            ids: BTreeMap::new(),
            whole: BTreeMap::new(),
            next,
        }
    }

    /// Numbers each id met in `body` outside the places of `unordered`, where what stands at a place of `drawn` is met whole. Returns each place of `unordered` that it reached, whose members are met after all the rest.
    pub(super) fn number_outside(
        &mut self,
        body: &Json,
        unordered: &[String],
        drawn: &BTreeSet<String>,
    ) -> Vec<String> {
        let mut met = Vec::new();
        let mut later = BTreeSet::new();
        ordered_texts(body, "", unordered, drawn, &mut later, &mut met);
        self.number(&met);
        unordered
            .iter()
            .filter(|place| later.contains(*place))
            .cloned()
            .collect()
    }

    /// Numbers each id met in the members of each of `places` in `body`, in that order, each as its members stand, where what stands at a place of `drawn` is met whole.
    pub(super) fn number_within(
        &mut self,
        body: &Json,
        places: &[String],
        drawn: &BTreeSet<String>,
    ) {
        let mut met = Vec::new();
        for place in places {
            if let Some(members) = body.at(place) {
                ordered_texts(members, place, &[], drawn, &mut BTreeSet::new(), &mut met);
            }
        }
        self.number(&met);
    }

    /// Returns `text` with every id that the question does not hold taken out.
    pub(super) fn unnumbered(&self, text: &str) -> String {
        rewritten(text, |id| {
            self.asked.get(id).map_or_else(String::new, String::clone)
        })
    }

    /// Numbers each id of `met` that the question does not hold and that is not numbered yet, in order.
    fn number(&mut self, met: &[Met]) {
        for text in met {
            match text {
                Met::Text(text) => {
                    for id in uuids(text) {
                        if !self.asked.contains(id) && !self.ids.contains_key(id) {
                            let fixed = self.fixed();
                            self.ids.insert(id.to_owned(), fixed);
                        }
                    }
                }
                Met::Drawn(id) => {
                    if !self.whole.contains_key(id) {
                        let fixed = self.fixed();
                        self.whole.insert(id.clone(), fixed);
                    }
                }
            }
        }
    }

    /// Returns the next fixed id, and counts it.
    fn fixed(&mut self) -> String {
        let id = format!("{FIXED_ID}{:012x}", self.next);
        self.next += 1;
        id
    }

    /// Returns what stands in the place of `id`: the question's own as it is, one of the run's by its number, and one not numbered yet nothing.
    fn put(&self, id: &str) -> String {
        if self.asked.contains(id) {
            return id.to_owned();
        }
        self.ids.get(id).cloned().unwrap_or_default()
    }
}

/// What stands at a place where the engine says it drew an id: its text, or the line of a value that is no text.
fn whole(value: &Json) -> String {
    value.text().map_or_else(|| line(value), str::to_owned)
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

/// Adds the texts of `value`, at `at`, to `met` in the order in which ids are met, each member's name before what it holds, outside the places of `unordered`; each of those that it reaches is put in `later`, and what stands at a place of `drawn` is met whole.
fn ordered_texts(
    value: &Json,
    at: &str,
    unordered: &[String],
    drawn: &BTreeSet<String>,
    later: &mut BTreeSet<String>,
    met: &mut Vec<Met>,
) {
    if unordered.iter().any(|place| place == at) {
        later.insert(at.to_owned());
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

/// Returns `value`, at `at`, with each id that the run drew put as `fixed` puts it, and what stands at each place of `drawn` as its fixed id, or as an empty text where it is not numbered yet.
pub(super) fn replaced(value: &Json, at: &str, fixed: &Fixed, drawn: &BTreeSet<String>) -> Json {
    if drawn.contains(at) {
        return Json::Text(fixed.whole.get(&whole(value)).cloned().unwrap_or_default());
    }
    match value {
        Json::Text(text) => Json::Text(in_place_of(text, fixed)),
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
                    (in_place_of(name, fixed), item)
                })
                .collect(),
        ),
        Json::Null | Json::Bool(_) | Json::Number(_) => value.clone(),
    }
}

/// Returns `text` with each id written as a version-4 UUID in it put as `fixed` puts it.
pub(super) fn in_place_of(text: &str, fixed: &Fixed) -> String {
    rewritten(text, |id| fixed.put(id))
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
