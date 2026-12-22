// SPDX-License-Identifier: Apache-2.0
//! What a kind's work is written with in Rust: [`effect`], which makes a kind of a handler and works out its manifest from the handler's types, what a handler states and is given, and the [`Worker`] that carries a program's kinds.
//!
//! A manifest is worked out, never written by hand (manifest §5): its configuration is the schema of the type that the handler takes, as it is read, its port `main` the schema of the type that it gives, as it is written, and its failures those that the kind states, each with the schema of its details. The description, the kind and the examples are stated beside the handler, since no code says them. What no manifest can state is refused, with its reason, where the manifest is worked out.
//!
//! The library imports the published language alone (`crates/map.toml`), so a kind's author takes no part of the engine with it.

mod attempt;
mod described;
mod effect;
mod failure;
mod job;
mod manifested;
mod read;
mod secret;
pub mod takes;
mod withheld;
mod worker;

pub use effect::{Effect, effect};
pub use failure::{Details, Failed, NoDetails, Retryable, StatedFailure};
pub use graphs::{ConnectionField, Exhausted, Retry};
pub use job::Job;
pub use manifested::NotAnEffect;
pub use secret::NotInForm;
pub use withheld::Withheld;
pub use worker::{NotCarried, Worker};
