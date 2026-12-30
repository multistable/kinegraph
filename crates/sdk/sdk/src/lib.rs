// SPDX-License-Identifier: Apache-2.0
//! What a kind's work is written with in Rust: [`effect`], which makes a kind of a handler and works out its manifest from the handler's types, what a handler states and is given, the [`Worker`] that carries a program's kinds, and the [`Server`] that a worker calls.
//!
//! Its part for Temporal, with which a [`Worker`] serves the Temporal runner too, is `kinegraph-sdk-temporal`, a crate of its own, since it names Temporal's library. It comes with the feature `temporal`, off unless a worker's author asks for it.
//!
//! A manifest is worked out, never written by hand (manifest §5): its configuration is the schema of the type that the handler takes, as it is read, its port `main` the schema of the type that it gives, as it is written, and its failures those that the kind states, each with the schema of its details. The description, the kind and the examples are stated beside the handler, since no code says them. What no manifest can state is refused, with its reason, where the manifest is worked out.
//!
//! The library may import its own row, the published language and the plumbing alone (`crates/map.toml`), so a kind's author takes none of the engine's contexts or mechanisms with it.

mod attempt;
mod described;
mod effect;
mod failure;
mod job;
mod manifested;
mod read;
mod secret;
mod server;
pub mod takes;
mod withheld;
mod worker;

pub use effect::{Effect, effect};
pub use failure::{Details, Failed, NoDetails, Retryable, StatedFailure};
pub use graphs::{ConnectionField, Exhausted, Retry};
pub use job::Job;
pub use manifested::NotAnEffect;
pub use output::{Class, Context};
pub use secret::NotInForm;
pub use server::{Answered, NotStarted, Refused, Server, Unstarted};
pub use withheld::Withheld;
#[cfg(feature = "temporal")]
pub use worker::Temporal;
pub use worker::{NotCarried, NotRun, Worker};
