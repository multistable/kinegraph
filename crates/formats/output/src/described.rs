// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives: the program's description under `program`, or one leaf's under `leaf` (command line §7).

mod effect;
mod error;
mod leaf;
mod program;

use schemars::{JsonSchema, Schema};
use serde::Serialize;

pub use effect::Effect;
pub use error::LeafError;
pub use leaf::{Asks, Lasting, Leaf, LeafDescription, NotALeaf, ResultSchema};
pub use program::Program;

/// What `describe` gives: the program, or one leaf, under the name of what it describes. Its cases are told apart by their one key, `program` or `leaf`: an object of one member of another name is what a later build gives of a name of another kind (command line §7).
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(transform = described_later)]
pub enum Described {
    /// The program, by `kinegraph describe`.
    Program(Program),
    /// One leaf, by `kinegraph describe <path>`.
    Leaf(LeafDescription),
}

/// Adds to what `describe` gives the case of a name of a kind that a later build describes: an object of one member, named neither `program` nor `leaf`.
fn described_later(schema: &mut Schema) {
    let said = "Of a case that a later build adds: what `describe` gives of a name of another kind, under the one key that names that kind (command line §7).";
    crate::open::add_one_key_later(schema, "DescribedLater", said);
}
