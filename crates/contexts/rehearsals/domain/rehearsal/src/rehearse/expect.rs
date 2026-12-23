// SPDX-License-Identifier: Apache-2.0
//! What a rehearsal finds of a scenario's expectations, where the run ended (scenario §5, §6): of `status`, the run's status where it is another; and of `tokens`, each entry that no token of the record fits, read against the record in order, with the token found in its stead.

use pointer::{Pointer, array_index};
use rehearsals::{Difference, Expect, ExpectedToken, FoundToken};
use runs::Status;
use runs::record::Token;
use serde_json::Value;

/// Returns each way in which a run that ended with `status` and emitted `tokens`, as its record holds them in the order in which the machine took them, is not what `expect` expects, in the order of the expectations (scenario §5, §6): of `status`, then of each entry of `tokens`, in the list's order.
pub(super) fn differences(
    expect: Option<&Expect>,
    status: Status,
    tokens: &[Token],
) -> Vec<Difference> {
    let Some(expect) = expect else {
        return Vec::new();
    };
    let of_status = (expect.status)
        .filter(|expected| *expected != status)
        .map(|expected| Difference::Status {
            at: Pointer::root().key("expect").key("status"),
            expected,
            found: status,
        });
    let entries = expect.tokens.as_deref().unwrap_or_default();
    of_status
        .into_iter()
        .chain(of_tokens(entries, tokens))
        .collect()
}

/// Returns each entry of `entries` that no token of `tokens` fits, read in order (scenario §5): the first entry is matched by the first token that fits it, and each later one by the first that fits it after the match of the entry before. An entry that no token fits is a difference, and the entry after it is tried from where that one was. Its `found` is the first token after that point of the entry's node, on the entry's port where it names one, or none where there was none (scenario §6).
fn of_tokens(entries: &[ExpectedToken], tokens: &[Token]) -> Vec<Difference> {
    let mut from = 0_usize;
    let mut differences = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let after = tokens.get(from..).unwrap_or_default();
        match after.iter().position(|token| fits(entry, token)) {
            Some(place) => from = from.saturating_add(place).saturating_add(1),
            None => differences.push(Difference::Token {
                at: Pointer::root().key("expect").key("tokens").index(index),
                expected: entry.clone(),
                found: (after.iter())
                    .find(|token| of_its_node(entry, token))
                    .map(|token| found(entry, token)),
            }),
        }
    }
    differences
}

/// Returns whether `token` fits `entry` (scenario §5): it is of the entry's node, on its port where it names one, and at each of its pointers its payload holds a value equal to the entry's (types §2.6). A pointer that leads nowhere in the payload equals nothing.
fn fits(entry: &ExpectedToken, token: &Token) -> bool {
    of_its_node(entry, token)
        && (entry.holds.iter().flatten()).all(|(pointer, expected)| {
            at(&token.payload, pointer).is_some_and(|value| equal(value, expected))
        })
}

/// Returns whether `token` is of `entry`'s node, and on its port where it names one.
fn of_its_node(entry: &ExpectedToken, token: &Token) -> bool {
    token.node == entry.node && entry.port.as_ref().is_none_or(|port| *port == token.port)
}

/// Returns the token found in the stead of `entry` (scenario §6): `token`'s port, and what its payload holds at each of the entry's pointers, a pointer that leads nowhere left out.
fn found(entry: &ExpectedToken, token: &Token) -> FoundToken {
    FoundToken {
        port: token.port.clone(),
        holds: (entry.holds.iter().flatten())
            .filter_map(|(pointer, _)| {
                at(&token.payload, pointer).map(|value| (pointer.clone(), value.clone()))
            })
            .collect(),
    }
}

/// Returns what `value` holds at `pointer`, or none where it leads nowhere: a step into an object names a member, and one into a list an index, written as RFC 6901 writes one.
fn at<'v>(value: &'v Value, pointer: &Pointer) -> Option<&'v Value> {
    pointer.steps().try_fold(value, |value, step| match value {
        Value::Object(members) => members.get(&step),
        Value::Array(items) => array_index(&step).and_then(|index| items.get(index)),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => None,
    })
}

/// Returns whether two values are equal (types §2.6): they have one canonical form, so no value changes its type to be compared, a number equals another of the same value however each is written, and an object equals another of the same members in any order. A value that has no canonical form equals nothing.
fn equal(one: &Value, other: &Value) -> bool {
    matches!(
        (canonical::canonical(one), canonical::canonical(other)),
        (Ok(one), Ok(other)) if one == other
    )
}
