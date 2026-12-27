// SPDX-License-Identifier: Apache-2.0
//! What the published language of graphs writes, the rules of the check's findings with their examples, the digest, the names and the version that it reads back, the version that an object states, the names whose form it judges, a value of JSON made a literal, the error types that the engine makes, an instant as the engine writes it and as one is given to it, and what a retry's fields and `timeout_seconds`, and a node's `join` and `on_error`, take where they are left out, and each bound that `bounds` names: of a node's label, a wait's `duration_seconds`, a held firing's window, an expression, a predicate and a pattern.

mod digests;
mod errors;
#[path = "instants/texts.rs"]
mod instant_texts;
mod instants;
mod judged;
mod left_out;
mod literals;
mod name_texts;
mod pages;
mod read;
mod rules;
mod stated_bounds;
#[path = "../../../access/tests/access/tables.rs"]
mod tables;
#[cfg(test)]
mod values;
mod version_texts;
mod versions;
mod written;
