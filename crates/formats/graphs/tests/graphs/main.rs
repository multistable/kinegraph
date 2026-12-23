// SPDX-License-Identifier: Apache-2.0
//! What the published language of graphs writes, the digest and the names that it reads back, the names whose form it judges, a value of JSON made a literal, the error types that the engine makes, and what a retry's fields and `timeout_seconds`, and a node's `join` and `on_error`, take where they are left out, and the bounds of a node's label and of a wait's `duration_seconds`.

mod digests;
mod errors;
mod judged;
mod left_out;
mod literals;
mod name_texts;
mod read;
mod stated_bounds;
#[path = "../../../access/tests/access/tables.rs"]
mod tables;
mod values;
mod written;
