// SPDX-License-Identifier: Apache-2.0
//! What the program says of itself, and the schema by which other languages read it.
//!
//! [`Description`] is what `kinegraph describe` prints. The types here are the source: the files that [`generated`] lists are written from them, and every other language's types are written from those files.

mod context;
mod description;
mod generated;

pub use context::Context;
pub use description::Description;
pub use generated::{Generated, generated};
