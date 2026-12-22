// SPDX-License-Identifier: Apache-2.0
//! The checks of the validator: each keyword of the language of types and each refinement, the
//! keywords that judge a list or an object as a whole, a key that is missing, numbers, the two
//! drafts, the documents that a reference names, the schemas that are not read, and the order of what a value does not meet.

#[cfg(test)]
mod collections;
#[cfg(test)]
mod documents;
#[cfg(test)]
mod drafts;
#[cfg(test)]
mod expectations;
#[cfg(test)]
mod keywords;
#[cfg(test)]
mod missing;
#[cfg(test)]
mod numbers;
#[cfg(test)]
mod order;
#[cfg(test)]
mod positions;
#[cfg(test)]
mod unread;

#[cfg(test)]
use kinegraph_validator::{Unmet, Validator};
#[cfg(test)]
use pointer::Pointer;
#[cfg(test)]
use serde_json::Value;

/// Returns the pointer that `text` writes.
#[cfg(test)]
fn at(text: &str) -> Pointer {
    text.parse().unwrap()
}

/// Returns what `value` does not meet of `schema`, which is read.
#[cfg(test)]
fn unmet(schema: &Value, value: &Value) -> Vec<Unmet> {
    Validator::new(schema).unwrap().unmet(value)
}
