// SPDX-License-Identifier: Apache-2.0
//! The published language of graphs: the document, the manifest and the lock file, the digest that names a revision, a finding of the check and the rules of what it finds, the error types that the engine makes, and the [`bounds`] of an expression, a predicate and a pattern (bounds §2), of a node's label and a held firing's window (document §2) and of a wait's `duration_seconds` (kinds §4), with what a retry's numbers and a node's `timeout_seconds` take where the node and its kind's manifest both leave them out.
//!
//! The types here, save the digest, a finding and the engine's error types, are the source of the schemas by which other languages read the three files, as `docs/spec/document.md`, `docs/spec/manifest.md` and `docs/spec/providers.md` state them. A schema says what each field holds and in what form; what it cannot say, such as two nodes that share an id, is the check's (document §7, manifest §7). The types are written, never read, save a digest, which is read as it is written wherever one is stored, and four names that runs reads back from what a runner stored: a name in a document, a kind's name and its version, and an error type. These kinds of function make a type from what a caller holds: a `written`, which gives a workflow's name, a name in a document, a kind's name, its version, both, and an error type only from a text of the form that its schema states, what a position takes ([`Takes`]) only from one of the words that `x-takes` writes (manifest §2), which no schema states, and a node's [`Join`] and its [`OnError`], and a retry's [`Exhausted`], only from one of the words that the document writes for each; [`Literal::of`], which makes a literal of a value of JSON where no object in it holds the key `$expr`, by the rule that a literal's schema states; [`KindAndVersion::of`], which joins a kind's name and its version as a document writes them; [`Digest::from_sha256`], which writes the 32 bytes of a SHA-256 hash as a digest, in the one form that deployments §1 writes; and [`Rule::named`], which gives the rule that has a name, or none. The error types that the engine makes (errors §3) are neither written nor read as JSON: they are one closed set, [`EngineErrorType`], each reached from an open [`ErrorType`] by its word and giving its word back, and a kind's own stays an open `ErrorType`; of which kinds an attempt can fail with an error type is [`FailsAnAttempt`] (errors §5). The set has no schema yet, and no client's language writes it out. A [`Finding`] is the check's, as types §3 states it, and is published where a refusal of a deployment holds one, in the problem's schema (`contracts/schemas/problem.v1.json`), and where a scenario's refusal holds one, in the rehearsal's schema (`contracts/schemas/rehearsal.v1.json`). The check reads a file by its own parse, which keeps each value's line and column. A finding's [`Rule`] is the name of what the check found, one of a list that is generated for every client and to which a later release may add, each rule with its title, its fix and an example, generated for every client as `contracts/rules.json`.

pub mod bounds;
mod digest;
mod document;
mod errors;
mod finding;
mod format;
mod guard;
mod manifest;
mod names;
mod rule;
mod value;

pub use digest::{Digest, NotADigest};
pub use document::{Document, Edge, Exhausted, Join, MessageEdge, Node, OnError, Retry};
pub use errors::{AnotherAttempt, EngineErrorType, FailsAnAttempt};
pub use finding::{Finding, Location};
pub use format::One;
pub use guard::{
    Affix, AgainstLiteral, Comparand, Guard, Joined, Match, Membership, Negated, Order, Predicate,
    Test,
};
pub use manifest::{
    ConnectionField, Effect, EffectPort, EffectPorts, Example, LockFile, Manifest, NodeKinds,
    NodePorts, Process, ProcessPort, Runner, StatedFailure, Takes, Trigger,
};
pub use names::{
    ErrorType, KindAndVersion, KindName, KindVersion, Name, TriggerKindName, WorkflowName,
};
pub use rule::{LOWER_WORDS_PATTERN, Rule};
pub use value::{Expression, Literal, Object, Value};
