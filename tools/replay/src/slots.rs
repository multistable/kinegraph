// SPDX-License-Identifier: Apache-2.0
//! The slots: what asks this engine the cases of one call of one set, and gives back what it answered.
//!
//! A slot is filled by the change that makes this engine answer its call: it adds an arm to `engine`, which names the set by its number and the call as the cases name it. Until then the cases of that call are open.

use crate::case::Type;
use crate::json::Json;

mod expressions;

/// A slot: asks this engine the question whose arguments it is given, `in` as the case holds it, and returns what the engine answered.
pub type Slot = fn(&Json) -> Answer;

/// The slots, by the number of a set and the name of a call: none where the slot is not filled.
pub type Slots<'a> = &'a dyn Fn(usize, &str) -> Option<Slot>;

/// What this engine answered a case's question.
#[derive(Clone, Debug)]
pub enum Answer {
    /// The call returned.
    Returned(Returned),
    /// The call refused, with the name of its error, as the case names one. Its wording is never compared, so an answer holds none.
    Refused(String),
}

/// What a call returned, and where the run made what it holds.
#[derive(Clone, Debug)]
pub struct Returned {
    /// The value.
    pub value: Json,
    /// Each argument that the call changed, by name, as the call left it: empty where it changed none.
    pub left: Vec<(String, Json)>,
    /// What JSON cannot say of a value of the answer, by its pointer from the case's root: `/out/returned…` or `/out/left/…`. Its order counts: of two sets, or of two mappings written as pairs, that stand in no set, the members of the one listed first are numbered first.
    pub types: Vec<(String, Type)>,
    /// Each place that holds an id that the engine drew, and that is not written as a version-4 UUID, by pointer. One that is, is found by its text.
    pub drawn: Vec<String>,
}

/// The slots of this engine: those of set 3 for `validate_jsonata` and `evaluate_jsonata`, the calls of `JSONata`, and none other.
#[must_use]
pub fn engine(set: usize, call: &str) -> Option<Slot> {
    match (set, call) {
        (3, "validate_jsonata") => Some(expressions::validate as Slot),
        (3, "evaluate_jsonata") => Some(expressions::evaluate as Slot),
        _ => None,
    }
}
