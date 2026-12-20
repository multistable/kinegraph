// SPDX-License-Identifier: Apache-2.0
//! What stands in for an engine in a slot: answers made by hand.

use replay::{Answer, Json, Kind, Returned};

/// The fixed id that the invented questions hold.
pub(crate) const FIXED: &str = "00000000-0000-4000-8000-000000000001";

/// Returns a text.
pub(crate) fn text(text: &str) -> Json {
    Json::Text(text.to_owned())
}

/// Returns a number written as `written`.
pub(crate) fn number(written: &str) -> Json {
    Json::Number(written.to_owned())
}

/// Returns an object of `members`, in their order.
pub(crate) fn object(members: &[(&str, Json)]) -> Json {
    Json::Object(
        members
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    )
}

/// Returns what a call returned, with nothing else said of it.
pub(crate) fn returned(value: Json) -> Returned {
    Returned {
        value,
        left: Vec::new(),
        types: Vec::new(),
        clocked: Vec::new(),
        drawn: Vec::new(),
    }
}

/// Returns an answer of `value`, with nothing else said of it.
pub(crate) fn answer(value: Json) -> Answer {
    Answer::Returned(returned(value))
}

/// Returns an answer of `value`, whose value at the case's place `at` is of `kind`.
pub(crate) fn typed(value: Json, at: &str, kind: Kind) -> Answer {
    Answer::Returned(Returned {
        types: vec![(at.to_owned(), kind)],
        ..returned(value)
    })
}
