// SPDX-License-Identifier: Apache-2.0
//! What `describe` gives: the program's description under `program`, or one leaf's under `leaf` (command line §7).

mod effect;
mod error;
mod leaf;
mod program;

use schemars::JsonSchema;
use serde::Serialize;

pub use effect::Effect;
pub use error::LeafError;
pub use leaf::{Asks, Lasting, Leaf, LeafDescription, NotALeaf, ResultSchema};
pub use program::{PROGRAM, Program};

/// What `describe` gives: the program, or one leaf, under the name of what it describes.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Described {
    /// The program, by `kinegraph describe`.
    Program(Program),
    /// One leaf, by `kinegraph describe <path>`.
    Leaf(LeafDescription),
}
