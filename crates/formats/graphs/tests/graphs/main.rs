// SPDX-License-Identifier: Apache-2.0
//! What the published language of graphs writes, the digest and the names that it reads back, the names whose form it judges, a value of JSON made a literal, and the error types that the engine makes.

mod digests;
mod errors;
mod judged;
mod literals;
mod name_texts;
mod read;
#[path = "../../../access/tests/access/tables.rs"]
mod tables;
mod values;
mod written;
