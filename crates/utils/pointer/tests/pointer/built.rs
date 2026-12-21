// SPDX-License-Identifier: Apache-2.0
//! What the tests share: a pointer built one step at a time, and the text of each step that built one.

use kinegraph_pointer::{Pointer, Step};

/// Returns the pointer that `key` and `index` build through `steps`, one step at a time, from the whole value.
pub(crate) fn one_at_a_time(steps: &[Step]) -> Pointer {
    (steps.iter()).fold(Pointer::root(), |pointer, step| match step {
        Step::Key(key) => pointer.key(key),
        Step::Index(index) => pointer.index(*index),
    })
}

/// Returns the text of each step of `steps`: a key as it is, and an index in decimal.
pub(crate) fn texts(steps: &[Step]) -> Vec<String> {
    (steps.iter())
        .map(|step| match step {
            Step::Key(key) => key.clone(),
            Step::Index(index) => index.to_string(),
        })
        .collect()
}
