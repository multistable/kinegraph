// SPDX-License-Identifier: Apache-2.0
//! What the program says of itself, and the schemas by which other languages read the published language.
//!
//! [`Description`] is what `kinegraph describe` prints. [`Problem`] is the body of every reply that refuses, made from a [`Refusal`]; [`ProblemRead`] is that body as a client reads it, which may name a reason that this build does not know; and [`Reasons`] is what the server answers of the reasons that a refusal names. [`StoreRefusal`] is the program's own refusal of a store that a server does not start on, or that `migrate` does not move. These types, and those of each context's crate in `crates/formats`, are the source: the files that [`generated`] lists are written from them, and every other language's types are written from those files.

mod answers;
mod class;
mod context;
mod description;
mod generated;
mod line;
mod problem;
mod problem_read;
mod reason;
mod reasons;
mod refusal;
mod store;

pub use answers::Answers;
pub use class::Class;
pub use context::Context;
pub use description::Description;
pub use generated::{Generated, generated, scenario_schema};
pub use line::{Code, Layer, ProgramReason, SettingRefusal};
pub use problem::Problem;
pub use problem_read::ProblemRead;
pub use reason::Reason;
pub use reasons::{ReasonItem, Reasons};
pub use refusal::{
    CredentialRefusedDetails, ForbiddenDetails, MalformedDetails, MalformedFound, Refusal,
    SenderUnprovenDetails, TooLargeDetails, VersionUnspokenDetails,
};
pub use store::{StoreRefusal, StoreRefused, StoreUnreachable};
