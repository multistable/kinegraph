// SPDX-License-Identifier: Apache-2.0
//! The published language of graphs: the document, the manifest and the lock file, the digest that names a revision, a finding of the check and the rules of what it finds, the error types that the engine makes, an [`Instant`] as the engine writes one and a [`GivenInstant`] as one is given to it (types §2.6), and the [`bounds`] of an expression, a predicate and a pattern (bounds §2), of a node's label and a held firing's window (document §2) and of a wait's `duration_seconds` (kinds §4), with what a retry's numbers and a node's `timeout_seconds` take where the node and its kind's manifest both leave them out.
//!
//! The types here, save the digest, a finding, the engine's error types and the protocol's stated version, are the source of the schemas by which other languages read the three files, as `docs/spec/document.md`, `docs/spec/manifest.md` and `docs/spec/providers.md` state them. A schema says what each field holds and in what form; what it cannot say, such as two nodes that share an id, is the check's (document §7, manifest §7). The types are written, never read, save a digest, which is read as it is written wherever one is stored, an instant and a given instant, each read as the head of `instant.rs` says, the names that are read back: the head of `names.rs` says which, and how each is read; and [`One`], the version 1 of a file's format or of a protocol: the head of `format.rs` says what it takes. A function named `written` makes its type only from a text that the format writes for that type, as its own doc says. The protocol's stated version, [`StatedProtocol`] and [`Unspoken`], is neither written nor read as JSON: the head of `format.rs` says what it tells apart. Nor are the error types that the engine makes (errors §3): they are the set that this build makes, [`EngineErrorType`], to which a later build may add one (API §9), each reached from an open [`ErrorType`] by its word and giving its word back, and a kind's own stays an open `ErrorType`; of which kinds an attempt can fail with an error type is [`FailsAnAttempt`] (errors §5). The set has no schema yet, and no client's language writes it out. A [`Finding`] is the check's, as types §3 states it, and is published where a refusal of a deployment holds one, in the problem's schema (`contracts/schemas/problem.v1.json`), where a scenario's refusal holds one, in the rehearsal's schema (`contracts/schemas/rehearsal.v1.json`), and where the program's line holds one, in the line's schema (`contracts/schemas/line.v1.json`). The check reads a file by its own parse, which keeps each value's line and column. A finding's [`Rule`] is the name of what the check found, one of a list that is generated for every client and to which a later release may add, each rule with its title, its fix and an example, generated for every client as `contracts/rules.json`.

pub mod bounds;
mod digest;
mod document;
mod errors;
mod finding;
mod format;
mod guard;
mod instant;
mod manifest;
mod names;
mod rule;
mod value;

pub use digest::{Digest, NotADigest, digits_of};
pub use document::{Document, Edge, Exhausted, Join, MessageEdge, Node, OnError, Retry};
pub use errors::{AnotherAttempt, EngineErrorType, FailsAnAttempt};
pub use finding::{Finding, Location};
pub use format::{One, StatedProtocol, Unspoken};
pub use guard::{
    Affix, AgainstLiteral, Comparand, Guard, Joined, Match, Membership, Negated, Order, Predicate,
    Test,
};
pub use instant::{GivenInstant, Instant, NotAnInstant, duration_of};
pub use manifest::{
    ConnectionField, Effect, EffectPort, EffectPorts, Example, LockFile, Manifest, NodeKinds,
    NodePorts, Process, ProcessPort, Runner, StatedFailure, Takes, Trigger,
};
pub use names::{
    ErrorType, KindAndVersion, KindName, KindVersion, NAMESPACE_OF_KINDS, Name, TriggerKindName,
    WorkflowName, is_namespace,
};
pub use rule::{LOWER_WORDS_PATTERN, Rule};
pub use value::{Expression, Literal, Object, Value};

/// The most bytes that a value takes, counted in its canonical form (bounds §1). With [`VALUE_DEEPEST`], it is a value's bound, stated once, for each point at which a value enters (types §2.5), for a label's text and for a deployment's evidence.
pub const VALUE_MOST_BYTES: usize = 1_048_576;

/// The deepest that a value nests, an object or a list being one deeper than the deepest value that it holds (bounds §1).
pub const VALUE_DEEPEST: usize = 128;
