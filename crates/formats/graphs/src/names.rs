// SPDX-License-Identifier: Apache-2.0
//! The names that the three files write, each with the form that its page gives it.
//!
//! A name is compared exactly as it is written, so its form is all that a schema can say of it. [`Name`], [`KindName`], [`KindVersion`] and [`ErrorType`] are read back as they are written, judging nothing, as their constructors judge nothing. Whether the name names something that is there, such as a node that an edge leaves, is the check's.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A workflow's name in its space: groups of lower-case letters and digits, joined by single hyphens (document §1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct WorkflowName(#[schemars(pattern(r"^[a-z0-9]+(-[a-z0-9]+)*$"))] pub String);

/// A name in a document: letters, digits, `_` and `-`, as a node's id is written (document §2). A port, a message edge and a receive are named so too.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct Name(#[schemars(pattern(r"^[A-Za-z0-9_-]+$"))] pub String);

impl Name {
    /// Returns the port `main`, on which a node emits what its work gives: the one port that an effect states, and the port of a trigger, a transform, a wait and a collect (manifest §3, document §5, kinds §2 to §4).
    #[must_use]
    pub fn main() -> Self {
        Self("main".to_owned())
    }

    /// Returns the port `error`, which every node that settles once has and on which nothing is emitted: an edge that leaves it reads the firing that failed (foundations §2.3, manifest §3).
    #[must_use]
    pub fn error() -> Self {
        Self("error".to_owned())
    }
}

/// A kind and its version, written `name@version` (document §2). A name with a namespace opens with it and a dot; a name with no namespace is one of kinegraph's own and has no dot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct KindAndVersion(
    #[schemars(pattern(
        r"^([a-z][a-z0-9_]*\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})@[A-Za-z0-9_.-]{1,64}$"
    ))]
    pub String,
);

/// A kind's name, as a document writes it before the `@` (manifest §1).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KindName(
    #[schemars(pattern(r"^([a-z][a-z0-9_]*\.[A-Za-z0-9_.-]{1,128}|[A-Za-z0-9_-]{1,128})$"))]
    pub  String,
);

impl KindAndVersion {
    /// Returns `kind` and `version` joined as a document writes them, `name@version` (document §2).
    #[must_use]
    pub fn of(kind: &KindName, version: &KindVersion) -> Self {
        Self(format!("{}@{}", kind.0, version.0))
    }

    /// Returns the kind's name, reading the text as one written `name@version`: what stands before its first `@`. The format judges no form, so of a text that holds no `@` it gives the whole text.
    #[must_use]
    pub fn kind(&self) -> KindName {
        let kind = self
            .0
            .split_once('@')
            .map_or(self.0.as_str(), |(kind, _)| kind);
        KindName(kind.to_owned())
    }

    /// Returns the kind's version, reading the text as one written `name@version`: what stands after its first `@`. The format judges no form, so of a text that holds no `@` it gives an empty version.
    #[must_use]
    pub fn version(&self) -> KindVersion {
        let version = self.0.split_once('@').map_or("", |(_, version)| version);
        KindVersion(version.to_owned())
    }
}

impl KindName {
    /// Returns whether the kind is one of kinegraph's own: a name with no namespace (manifest §1).
    #[must_use]
    pub fn is_own(&self) -> bool {
        !self.0.contains('.')
    }
}

/// The name of a kind that is not kinegraph's own, which has a namespace: the name of a trigger's kind (providers §2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub struct TriggerKindName(
    #[schemars(pattern(r"^[a-z][a-z0-9_]*\.[A-Za-z0-9_.-]{1,128}$"))] pub String,
);

/// An error type: two or more parts joined by dots, each a lower-case letter and then lower-case letters, digits and `_` (errors §2).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct ErrorType(#[schemars(pattern(r"^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$"))] pub String);

/// A kind's version, as a document writes it after the `@`: 1 to 64 of letters, digits, `_`, `.` and `-` (document §2).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct KindVersion(#[schemars(pattern(r"^[A-Za-z0-9_.-]{1,64}$"))] pub String);
